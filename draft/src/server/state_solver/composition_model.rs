//! Independent SAT replay for static structure composition. Input is the
//! server's validated declaration DAG and selected invariant job, never SMT text.
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(PartialEq)]
enum Scalar {
    Bool(bool),
    Int(i128),
}
use Scalar::*;

fn read(kind: &str, value: &Value) -> Option<Scalar> {
    if kind == "Bool" {
        return Some(Bool(value.as_bool()?));
    }
    let n = value
        .as_i64()
        .map(i128::from)
        .or_else(|| value.as_u64().map(i128::from))?;
    let fits = match kind {
        "I8" => i8::try_from(n).is_ok(),
        "I16" => i16::try_from(n).is_ok(),
        "I32" => i32::try_from(n).is_ok(),
        "I64" => i64::try_from(n).is_ok(),
        "U8" => u8::try_from(n).is_ok(),
        "U16" => u16::try_from(n).is_ok(),
        "U32" => u32::try_from(n).is_ok(),
        "U64" => u64::try_from(n).is_ok(),
        _ => false,
    };
    fits.then_some(Int(n))
}

fn binary(op: &str, a: Scalar, b: Scalar) -> Option<Scalar> {
    Some(match (op, a, b) {
        ("and", Bool(x), Bool(y)) => Bool(x && y),
        ("or", Bool(x), Bool(y)) => Bool(x || y),
        ("eq" | "ne", x, y) if matches!((&x, &y), (Bool(_), Bool(_)) | (Int(_), Int(_))) => {
            Bool((x == y) == (op == "eq"))
        }
        ("lt", Int(x), Int(y)) => Bool(x < y),
        ("le", Int(x), Int(y)) => Bool(x <= y),
        ("gt", Int(x), Int(y)) => Bool(x > y),
        ("ge", Int(x), Int(y)) => Bool(x >= y),
        ("add", Int(x), Int(y)) => Int(x.checked_add(y)?),
        ("sub", Int(x), Int(y)) => Int(x.checked_sub(y)?),
        _ => return None,
    })
}

struct Replay<'a> {
    deadline: Instant,
    fields: BTreeMap<Vec<String>, &'a str>,
    witness: &'a Value,
    used: Value,
}

impl Replay<'_> {
    fn eval(&mut self, prefix: &[String], node: &Value, depth: usize) -> Option<Scalar> {
        if depth > 128 || Instant::now() >= self.deadline {
            return None;
        }
        match node["op"].as_str()? {
            "bool" => Some(Bool(node["value"].as_bool()?)),
            "int" => Some(Int(node["value"].as_i64()?.into())),
            "field" if node["role"] == "self" && node["state"] == "current" => {
                let mut path = prefix.to_vec();
                for part in node["path"].as_array()? {
                    path.push(part.as_str()?.to_owned());
                }
                let kind = self.fields.get(&path)?;
                let mut source = self.witness;
                let mut dest = &mut self.used;
                for name in path {
                    source = source.get(&name)?;
                    dest = &mut dest[name];
                }
                let value = read(kind, source)?;
                *dest = source.clone();
                Some(value)
            }
            "not" => match self.eval(prefix, &node["operand"], depth + 1)? {
                Bool(x) => Some(Bool(!x)),
                _ => None,
            },
            "binary" => binary(
                node["operator"].as_str()?,
                self.eval(prefix, &node["left"], depth + 1)?,
                self.eval(prefix, &node["right"], depth + 1)?,
            ),
            _ => None,
        }
    }
}

// Expand every occurrence, including repeated child revisions. Evaluate all
// rules only after resolving their full paths against the declaration graph.
pub(super) fn check(
    job: &Value,
    structures: &Value,
    rows: &[Value],
    deadline: Instant,
) -> Option<()> {
    let [row] = rows else { return None };
    let root = job["struct_impl_hash"].as_str()?;
    let mut replay = Replay {
        deadline,
        fields: BTreeMap::new(),
        witness: row.get("witness")?,
        used: json!({}),
    };
    let mut pending = vec![(Vec::<String>::new(), root)];
    let mut scopes = Vec::new();
    while let Some((path, id)) = pending.pop() {
        if Instant::now() >= deadline || path.len() > 128 {
            return None;
        }
        let decl = &structures[id]["canonical_declaration"];
        if let Some(contract) = job["contracts"].get(id) {
            scopes.push((path.clone(), id, contract));
        }
        let parents = decl["parents"].as_array()?.iter().map(|p| (&p["name"], p));
        let fields = decl["fields"]
            .as_array()?
            .iter()
            .map(|f| (&f["name"], &f["type"]));
        for (name, ty) in parents.chain(fields).rev() {
            let mut child = path.clone();
            child.push(name.as_str()?.to_owned());
            if let Some(kind) = ty.as_str() {
                replay.fields.insert(child, kind);
            } else if let Some(pin) = ty.get("struct_impl_hash") {
                pending.push((child, pin.as_str()?));
            }
        }
    }
    if scopes.len() < 2 {
        return None;
    }
    let mut origins = Vec::new();
    for (path, id, contract) in scopes {
        let rules = contract["rules"].as_array()?;
        if rules.is_empty() {
            return None;
        }
        for rule in rules {
            if rule["kind"] != "invariant"
                || replay.eval(&path, &rule["predicate"], 0)? != Bool(true)
            {
                return None;
            }
            origins.push(json!({"component_path":path,"struct_impl_hash":id,
                "contract_hash":contract["contract_hash"].as_str()?,
                "rule_hash":rule["rule_hash"].as_str()?}));
        }
    }
    let expected =
        json!({"status":"VERIFIED","struct_impl_hash":root,"rules":origins,"witness":replay.used});
    (row == &expected && Instant::now() < deadline).then_some(())
}

pub(super) fn refusal(job: &Value) -> Value {
    json!({"struct_impl_hash":job["struct_impl_hash"],"status":"UNKNOWN",
           "reason":"joint state model replay failed or exceeded its budget"})
}
