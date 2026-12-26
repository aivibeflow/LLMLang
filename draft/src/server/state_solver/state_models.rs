//! Additional validation of trusted local SAT receipts. Only reached after
//! exact query, toolchain, environment and receipt integrity checks. Never
//! accepts a model from a package or supplies a proof on a cache miss.
use super::{composition_scopes, field_type, json, storage_kind, BTreeMap, Instant, Value};

#[derive(PartialEq, Clone, Copy)]
enum Scalar {
    Bool(bool),
    Int(i128),
}
use Scalar::*;

fn number(v: &Value) -> Option<i128> {
    v.as_i64()
        .map(i128::from)
        .or_else(|| v.as_u64().map(i128::from))
}

fn scalar(job: &Value, kind: &str, value: &Value) -> Option<Scalar> {
    if kind == "Bool" {
        return Some(Bool(value.as_bool()?));
    }
    let n = number(value)?;
    if let Some(decl) = job["record_enums"].get(kind) {
        let variants = decl["variants"].as_array()?;
        return (decl["copy_policy"] == "copyable"
            && variants.iter().all(|v| v["payload"] == json!([]))
            && usize::try_from(n).ok()? < variants.len())
        .then_some(Int(n));
    }
    let kind = storage_kind(job, kind).ok()?;
    let width = match kind {
        "I8" | "U8" => 8,
        "I16" | "U16" => 16,
        "I32" | "U32" => 32,
        "I64" | "U64" => 64,
        _ => return None,
    };
    let signed = kind.starts_with('I');
    let end = 1i128 << (width - i32::from(signed));
    let start = if signed { -end } else { 0 };
    (start..end).contains(&n).then_some(Int(n))
}

// State predicates use mathematical integers. Check field domains before
// evaluation. Fail back to Z3 on arithmetic outside the replay fragment.
fn eval(
    p: &Value,
    read: &mut impl FnMut(&str, Vec<String>) -> Option<Scalar>,
    depth: u8,
) -> Option<Scalar> {
    let next = depth.checked_sub(1)?;
    Some(match p["op"].as_str()? {
        "field" => read(
            p["role"].as_str()?,
            serde_json::from_value(p["path"].clone()).ok()?,
        )?,
        "int" => Int(number(&p["value"])?),
        "bool" => Bool(p["value"].as_bool()?),
        "not" => {
            let Bool(v) = eval(&p["operand"], read, next)? else {
                return None;
            };
            Bool(!v)
        }
        "binary" => match (
            p["operator"].as_str()?,
            eval(&p["left"], read, next)?,
            eval(&p["right"], read, next)?,
        ) {
            ("and", Bool(x), Bool(y)) => Bool(x && y),
            ("or", Bool(x), Bool(y)) => Bool(x || y),
            (op @ ("eq" | "ne"), x, y)
                if std::mem::discriminant(&x) == std::mem::discriminant(&y) =>
            {
                Bool((x == y) == (op == "eq"))
            }
            ("lt", Int(x), Int(y)) => Bool(x < y),
            ("le", Int(x), Int(y)) => Bool(x <= y),
            ("gt", Int(x), Int(y)) => Bool(x > y),
            ("ge", Int(x), Int(y)) => Bool(x >= y),
            ("add", Int(x), Int(y)) => Int(x.checked_add(y)?),
            ("sub", Int(x), Int(y)) => Int(x.checked_sub(y)?),
            _ => return None,
        },
        _ => return None,
    })
}

fn compatibility(job: &Value, structures: &Value, row: &Value) -> Option<Value> {
    if job["signature"]["compatibility"] != "static" {
        return None;
    }
    let roles = job["signature"]["roles"].as_array()?;
    let mut fields = BTreeMap::new();
    for member in row["witness"].as_array()? {
        let role = member["role"].as_str()?;
        let path: Vec<String> = serde_json::from_value(member["path"].clone()).ok()?;
        let sig = roles.iter().find(|r| r["name"] == role)?;
        let kind = field_type(&sig["shape"], &path, structures).ok()?;
        let literal = member["value"].as_str()?;
        let value = match literal {
            "True" => json!(true),
            "False" => json!(false),
            s => {
                let v: Value = serde_json::from_str(s).ok()?;
                if !v.is_number() || v.to_string() != s {
                    return None;
                }
                v
            }
        };
        fields.insert(
            (role.to_owned(), path),
            (scalar(job, kind, &value)?, literal),
        );
    }
    let mut used = BTreeMap::new();
    let mut hashes = Vec::new();
    for rule in job["rules"].as_array()? {
        if eval(
            &rule["predicate"],
            &mut |role, path| {
                let key = (role.to_owned(), path);
                let (v, literal) = fields.get(&key)?;
                used.insert(key, *literal);
                Some(*v)
            },
            64,
        )? != Bool(true)
        {
            return None;
        }
        hashes.push(&rule["rule_hash"]);
    }
    let witness = used
        .into_iter()
        .map(|((role, path), value)| json!({"role":role,"path":path,"value":value}))
        .collect::<Vec<_>>();
    Some(
        json!({"kind":"state_compatibility","contract_hash":job["contract_hash"],"mode":"static",
        "status":"VERIFIED","rule_hashes":hashes,"witness":witness}),
    )
}

fn composition(job: &Value, structures: &Value, row: &Value, deadline: Instant) -> Option<Value> {
    let scopes = composition_scopes(job, structures, deadline).ok()??;
    if scopes.len() < 2 {
        return None;
    }
    let shape = json!({"struct_impl_hash":job["struct_impl_hash"]});
    let mut rules = Vec::new();
    let mut witness = json!({});
    for (prefix, revision, contract) in scopes {
        for rule in contract["rules"].as_array()? {
            if Instant::now() >= deadline {
                return None;
            }
            if eval(
                &rule["predicate"],
                &mut |role, path| {
                    if role != "self" || path.is_empty() {
                        return None;
                    }
                    let full = prefix.iter().cloned().chain(path).collect::<Vec<_>>();
                    let kind = field_type(&shape, &full, structures).ok()?;
                    let mut input = &row["witness"];
                    let mut output = &mut witness;
                    for part in full {
                        input = input.get(&part)?;
                        output = output
                            .as_object_mut()?
                            .entry(part)
                            .or_insert_with(|| json!({}));
                    }
                    let v = scalar(job, kind, input)?;
                    *output = input.clone();
                    Some(v)
                },
                64,
            )? != Bool(true)
            {
                return None;
            }
            rules.push(json!({"component_path":prefix,"struct_impl_hash":revision,
                "contract_hash":contract["contract_hash"],"rule_hash":rule["rule_hash"]}));
        }
    }
    Some(
        json!({"struct_impl_hash":job["struct_impl_hash"],"status":"VERIFIED","rules":rules,"witness":witness}),
    )
}

pub(super) fn validate(
    section: &str,
    job: &Value,
    structures: &Value,
    rows: &[Value],
    deadline: Instant,
) -> Option<()> {
    let [row] = rows else { return None };
    let expected = match section {
        "state_compatibility_jobs" => compatibility(job, structures, row)?,
        "state_composition" => composition(job, structures, row, deadline)?,
        _ => return None,
    };
    (expected == *row).then_some(())
}

#[cfg(test)]
mod tests {
    use super::super::Cache;
    use super::*;
    use std::time::Duration;

    fn accepts(section: &str, job: &Value, structures: &Value, row: &Value) -> bool {
        let dir = tempfile::tempdir().unwrap();
        let cache = Cache {
            scope: "local".into(),
            semantics: json!(["language", "registry"]),
            directory: dir.path().into(),
        };
        let key = cache.key(section, job, structures).unwrap();
        cache.save(&key, std::slice::from_ref(row));
        let deadline = Instant::now() + Duration::from_secs(5);
        cache
            .read(&key, section, job, structures, deadline)
            .is_some()
    }

    fn lower() -> Value {
        json!({"rule_hash":"min","predicate":{"op":"binary","operator":"ge","left":{"op":"field","role":"self","path":["x"]},"right":{"op":"int","value":-20}}})
    }

    #[test]
    fn local_compatibility_requires_exact_model_even_with_valid_receipt_digest() {
        let job = json!({"signature":{"compatibility":"static","roles":[{"name":"self","shape":{"fields":[{"path":["x"],"type":"I32"}]}}]},"contract_hash":"c","rules":[lower()]});
        let row = json!({"kind":"state_compatibility","mode":"static","status":"VERIFIED","contract_hash":"c","rule_hashes":["min"],"witness":[{"role":"self","path":["x"],"value":"-20"}]});
        let hit = |v: &Value| accepts("state_compatibility_jobs", &job, &json!({}), v);
        assert!(hit(&row));
        for (field, value) in [
            ("/witness/0/value", json!("-21")),
            ("/witness/0/value", json!("2147483648")),
            ("/witness/0/value", json!("-020")),
            ("/witness/0/value", json!(-20)),
            ("/witness/0/role", json!("other")),
            ("/witness/0/path", json!(["y"])),
            ("/witness", json!([])),
            ("/contract_hash", json!("d")),
            ("/rule_hashes", json!(["other"])),
        ] {
            let mut bad = row.clone();
            *bad.pointer_mut(field).unwrap() = value;
            assert!(!hit(&bad), "{bad}");
        }
    }

    #[test]
    fn local_composition_requires_both_siblings_and_ordered_provenance() {
        let structures = json!({"root":{"canonical_declaration":{"parents":[{"name":"left","struct_impl_hash":"cell"}],"fields":[{"name":"right","type":{"struct_impl_hash":"cell"}}]}},"cell":{"canonical_declaration":{"parents":[],"fields":[{"name":"x","type":"I32"}]}}});
        let job = json!({"signature":{"roles":[]},"struct_impl_hash":"root","contracts":{"cell":{"contract_hash":"c","rules":[lower()]}}});
        let rules=["left","right"].map(|side|json!({"component_path":[side],"contract_hash":"c","struct_impl_hash":"cell","rule_hash":"min"}));
        let row = json!({"status":"VERIFIED","struct_impl_hash":"root","rules":rules,"witness":{"left":{"x":-20},"right":{"x":7}}});
        let hit = |v: &Value| accepts("state_composition", &job, &structures, v);
        assert!(hit(&row));
        for (field, value) in [
            ("/rules/0/component_path", json!(["right"])),
            ("/witness/right", json!({})),
            ("/witness/left/x", json!(-21)),
            ("/witness/right/x", json!(2147483648i64)),
            ("/rules", json!([rules[1], rules[0]])),
            ("/rules/1/struct_impl_hash", json!("stale")),
        ] {
            let mut bad = row.clone();
            *bad.pointer_mut(field).unwrap() = value;
            assert!(!hit(&bad), "{bad}");
        }
    }
}
