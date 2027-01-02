//! Concrete record values use logical field paths, never ABI offsets.
//! Traverse the exact declarations with an explicit stack. A shared child
//! declaration can occur at many different paths in one value.
use crate::{
    native_record, record_result, scalar_backend, structural_result, validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::BodyType,
    named_function_text::record_sum,
    structure::{sum_field, MemberType},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

mod lower;

fn bad() -> crate::ServerError {
    validation("unsupported or inconsistent function_case record projection")
}

fn pin(ty: &Value) -> Option<&str> {
    record_result::source_type(ty)["struct_impl_hash"].as_str()
}

pub(crate) fn covers(sig: &Value) -> bool {
    record_sum::covers(sig)
        || pin(&sig["result"]).is_some()
        || sig["parameters"]
            .as_array()
            .is_some_and(|ps| ps.iter().any(|p| pin(&p["type"]).is_some()))
}

// A scalar has the sole path "". A record may have no scalar fields.
#[derive(Serialize, Deserialize, Default)]
struct Shape {
    fields: BTreeMap<String, String>,
    invariants: Vec<(String, Value)>,
    // Private components begin with #, which cannot occur in a member name.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    sums: BTreeMap<String, Family>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    records: BTreeSet<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy)]
enum Family {
    Option,
    Result,
}

fn join(prefix: &str, field: &str) -> String {
    if prefix.is_empty() {
        field.to_owned()
    } else {
        format!("{prefix}.{field}")
    }
}

impl Shape {
    fn add(&mut self, path: String, kind: &str) -> Result<()> {
        let ty = kind.to_ascii_lowercase();
        if ty != "bool" && scalar_backend::integer_type(&ty).is_none() {
            return Err(validation(format!(
                "unsupported function_case record leaf {kind}"
            )));
        }
        if self.fields.insert(path, ty).is_some() {
            return Err(bad());
        }
        Ok(())
    }

    fn resolve(package: &Package, ty: &Value) -> Result<Self> {
        let mut shape = Self::default();
        let mut work = Vec::new();
        let mut budget = 65536usize;
        if let Some(id) = pin(ty) {
            work.push((String::new(), id.to_owned(), false));
        } else if let Some(k) = ty.as_str().filter(|k| !k.contains('<')) {
            shape.add(String::new(), k)?;
        } else {
            shape.branch(
                "",
                &record_sum::parse_type(ty).map_err(validation)?,
                &mut work,
                &mut budget,
            )?;
        }
        let mut active = BTreeSet::new();
        for (path, _, _) in &work {
            // The root record was already implicit in the original
            // certificate schema. Preserve that exact representation.
            if !path.is_empty() {
                shape.records.insert(path.clone());
            }
        }
        // Bound total expansion, including repeated occurrences of an empty
        // child and declared arrays. There is no separate path depth limit.
        while let Some((base, id, leave)) = work.pop() {
            if leave {
                active.remove(&id);
                continue;
            }
            if !active.insert(id.clone()) {
                return Err(validation("cyclic function_case record"));
            }
            let d = native_record::declaration(package, &id)?;
            if d.resource.is_some() || d.cleanup.is_some() || d.variants.is_some() {
                return Err(bad());
            }
            budget = budget
                .checked_sub(1 + d.fields.len() + d.parents.len())
                .ok_or_else(bad)?;
            work.push((String::new(), id, true));
            if let Some(contract) = d.contract_hash {
                if package.tables["contracts"]
                    .get(&contract)
                    .is_none_or(|c| c["contract_kind"] != "structure")
                {
                    return Err(bad());
                }
                for rule in package.tables["contract_rules"]
                    .values()
                    .filter(|r| r["contract_hash"] == contract)
                {
                    if rule["kind"] != "invariant" {
                        return Err(bad());
                    }
                    shape
                        .invariants
                        .push((base.clone(), rule["predicate"].clone()));
                }
            }
            for p in d.parents {
                work.push((join(&base, &p.name), p.struct_impl_hash, false));
            }
            for f in d.fields {
                let path = join(&base, &f.name);
                match f.kind {
                    MemberType::Structure { struct_impl_hash } => {
                        work.push((path, struct_impl_hash, false))
                    }
                    MemberType::Scalar(k) => match sum_field(&k) {
                        Some(ty) => shape.branch(&path, &ty, &mut work, &mut budget)?,
                        None => shape.add(path, &k)?,
                    },
                    MemberType::FixedArray { fixed_array: a } => {
                        budget = budget
                            .checked_sub(usize::try_from(a.length).map_err(validation)?)
                            .ok_or_else(bad)?;
                        for i in 0..a.length {
                            shape.add(format!("{path}[{i}]"), &a.element)?
                        }
                    }
                    MemberType::Constant { .. } => return Err(bad()),
                }
            }
        }
        Ok(shape)
    }

    // Recursion follows the bounded type annotation only. Record pins go to
    // the iterative declaration walker, including both arms of a Result.
    fn branch(
        &mut self,
        base: &str,
        ty: &BodyType,
        work: &mut Vec<(String, String, bool)>,
        budget: &mut usize,
    ) -> Result<()> {
        *budget = budget.checked_sub(1).ok_or_else(bad)?;
        let family = match ty {
            BodyType::Scalar(_) => {
                return self.add(base.into(), &ty.unified_annotation().map_err(validation)?)
            }
            BodyType::Record(id) => {
                work.push((base.into(), id.clone(), false));
                return Ok(());
            }
            BodyType::Option(item) => {
                self.branch(&join(base, "#some"), item, work, budget)?;
                Family::Option
            }
            BodyType::Result(ok, err) => {
                self.branch(&join(base, "#ok"), ok, work, budget)?;
                self.branch(&join(base, "#err"), err, work, budget)?;
                Family::Result
            }
            _ => return Err(bad()),
        };
        self.sums.insert(base.into(), family);
        self.add(join(base, "#tag"), "bool")
    }

    fn read(&self, path: &str, value: &Value, out: &mut BTreeMap<String, Value>) -> Result<()> {
        if let Some(family) = self.sums.get(path) {
            let obj = value.as_object().filter(|o| o.len() == 1).ok_or_else(bad)?;
            let (key, item) = obj.iter().next().ok_or_else(bad)?;
            let tag = match (family, key.as_str()) {
                (Family::Option, "some") | (Family::Result, "ok") => true,
                (Family::Option, "none") if item == true => false,
                (Family::Result, "err") => false,
                _ => {
                    return Err(validation(
                        "function_case constructor does not match record signature",
                    ))
                }
            };
            out.insert(join(path, "#tag"), json!(tag));
            if key != "none" {
                self.read(&join(path, &format!("#{key}")), item, out)?;
            }
        } else if self.records.contains(path) || (path.is_empty() && !self.fields.contains_key(""))
        {
            for (key, item) in value["record"].as_object().ok_or_else(bad)? {
                self.read(&join(path, key), item, out)?;
            }
        } else {
            let kind = self
                .fields
                .get(path)
                .ok_or_else(|| validation(format!("unknown function_case field {path}")))?;
            crate::changes::case_literal(value, kind, path)?;
            out.insert(path.into(), value.clone());
        }
        Ok(())
    }

    fn append(&self, value: &Value, args: &mut Vec<Value>) -> Result<()> {
        let mut supplied = BTreeMap::new();
        self.read("", value, &mut supplied)?;
        for (name, kind) in &self.fields {
            if let Some(v) = supplied.get(name) {
                args.push(v.clone());
            } else if conditions(name)
                .any(|(tag, positive)| supplied.get(&tag).is_some_and(|v| v != positive))
            {
                // A unique representation for inactive slots makes full
                // equality equivalent to equality of the tagged values.
                args.push(if kind == "bool" {
                    json!(false)
                } else {
                    json!(0)
                });
            } else {
                return Err(validation(format!("missing function_case field {name}")));
            }
        }
        Ok(())
    }
}

// Outer to inner, omitting a tag's own component.
fn conditions(path: &str) -> impl Iterator<Item = (String, bool)> + '_ {
    path.match_indices('#').filter_map(|(offset, _)| {
        let key = path[offset..].split('.').next()?;
        (key != "#tag").then(|| (format!("{}#tag", &path[..offset]), key != "#err"))
    })
}

#[derive(Serialize, Deserialize)]
struct Schema {
    signature: Value,
    inputs: Vec<Shape>,
    output: Shape,
}
impl Schema {
    fn new(package: &Package, sig: &Value) -> Result<Self> {
        let inputs = sig["parameters"]
            .as_array()
            .ok_or_else(bad)?
            .iter()
            .map(|p| Shape::resolve(package, &p["type"]))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            signature: sig.clone(),
            inputs,
            output: Shape::resolve(package, &sig["result"])?,
        })
    }
    fn expand(&self, case: &Value) -> Result<Value> {
        let values = case["args"]
            .as_array()
            .filter(|v| v.len() == self.inputs.len())
            .ok_or_else(bad)?;
        let mut args = Vec::new();
        for (shape, value) in self.inputs.iter().zip(values) {
            shape.append(value, &mut args)?
        }
        self.output
            .append(case["expect"].get("ok").ok_or_else(bad)?, &mut args)?;
        Ok(json!({"args":args,"expect":{"ok":true}}))
    }
}

pub(crate) fn validate(package: &Package, sig: &Value, rules: &[&Value]) -> Result<()> {
    let schema = Schema::new(package, sig)?;
    for rule in rules.iter().filter(|r| r["kind"] == "function_case") {
        schema.expand(&rule["predicate"])?;
    }
    Ok(())
}

pub(crate) fn expand(schema: &Value, case: &Value) -> Result<Value> {
    serde_json::from_value::<Schema>(schema.clone())?.expand(case)
}

pub(crate) fn project(package: &Package, row: &Value, sig: &Value, view: &mut Value) -> Result<()> {
    structural_result::checked_row(package, row)?.ok_or_else(bad)?;
    let schema = Schema::new(package, sig)?;
    let text = row["named_text"]["text"].as_str().ok_or_else(bad)?;
    let ast = &row["canonical_body"];
    let control = if ast["body"]["kind"] == record_sum::KIND {
        record_sum::control_tree(ast).map_err(validation)?
    } else {
        None
    };
    let mut calls = lower::Calls {
        package,
        row,
        pins: BTreeSet::new(),
        interfaces: BTreeSet::new(),
    };
    let (params, body) = lower::project(&schema, text, control.as_ref(), &mut calls)?;
    view["record_case"] = json!(schema);
    // A local implementation is a proof job in this module. An import
    // instead uses the retained public rules. The selected provider is
    // certified separately by the dependency gate before workspace proof.
    if !calls.pins.is_empty() {
        view["record_case"]["calls"] = json!(calls.pins);
    }
    let mut interfaces = Vec::new();
    for call in calls.interfaces {
        for rule in package.tables["contract_rules"].values().filter(|r| {
            r["contract_hash"] == call.required_contract_hash && r["kind"] == "function_case"
        }) {
            let summary = crate::hash(&(
                "mixed-interface-case/v1",
                &call,
                &rule["rule_hash"],
                &rule["predicate"],
            ))?;
            interfaces.push(json!({"callee":format!("interface_{}", call.required_interface_hash),
                "contract_hash":call.required_contract_hash, "rule_hash":rule["rule_hash"],"summary":summary}));
        }
    }
    if !interfaces.is_empty() {
        view["record_case"]["interfaces"] = Value::Array(interfaces);
    }
    view["typed_signature"] = json!({"params":params,"result":"bool"});
    view["canonical_body"] = body;
    Ok(())
}

pub(crate) fn normalize(case: &Value) -> Result<Value> {
    let mut case = case.clone();
    let Some(obj) = case.as_object_mut() else {
        return Err(bad());
    };
    for (key, node) in obj {
        let values: &mut [Value] = match key.as_str() {
            "args" => node.as_array_mut().ok_or_else(bad)?,
            "expect" => match node.get_mut("ok") {
                Some(v) => std::slice::from_mut(v),
                None => continue,
            },
            _ => continue,
        };
        for v in values {
            normalize_literal(v)?;
        }
    }
    Ok(case)
}

fn is_sum(fields: &Map<String, Value>) -> bool {
    fields.len() == 1
        && fields
            .keys()
            .any(|key| matches!(key.as_str(), "ok" | "err" | "some" | "none"))
}

fn normalize_literal(v: &mut Value) -> Result<()> {
    if let Some(fields) = v.as_object_mut().filter(|o| is_sum(o)) {
        return normalize_literal(fields.values_mut().next().ok_or_else(bad)?);
    }
    let Some(root) = v.get_mut("record") else {
        return Ok(());
    };
    if !root.is_object() {
        return Err(bad());
    }
    let mut work = vec![(String::new(), root.take())];
    let mut leaves = Map::new();
    while let Some((path, value)) = work.pop() {
        match value {
            Value::Object(ref fields) if !path.is_empty() && is_sum(fields) => {
                let mut item = value;
                normalize_literal(&mut item)?;
                if leaves.insert(path, item).is_some() {
                    return Err(validation("duplicate record path"));
                }
            }
            Value::Object(fields) => {
                if !path.is_empty() && fields.is_empty() {
                    return Err(bad());
                }
                for (name, item) in fields {
                    if name.is_empty() {
                        return Err(bad());
                    }
                    work.push((join(&path, &name), item));
                }
            }
            Value::Array(items) if !items.is_empty() => {
                for (i, item) in items.into_iter().enumerate() {
                    work.push((format!("{path}[{i}]"), item))
                }
            }
            _ => {
                if leaves.insert(path, value).is_some() {
                    return Err(validation("duplicate record path"));
                }
            }
        }
    }
    *root = Value::Object(leaves);
    Ok(())
}

// The private Bool result says whether all leaves match. Its uniqueness
// says nothing about the source record. A verified complete record_result
// instead fixes every leaf. Withhold evidence if that proof is missing.
pub(crate) fn finish(report: &mut Value, jobs: &Value, passed: bool) {
    let Some(jobs) = jobs.as_array().filter(|js| !js.is_empty()) else {
        return;
    };
    let Some(rows) = report
        .get_mut("function_cases")
        .and_then(Value::as_array_mut)
    else {
        return;
    };
    for row in rows.iter_mut().filter(|r| r["status"] == "VERIFIED") {
        for job in jobs
            .iter()
            .filter(|job| job["kind"] != "callee_precondition")
        {
            if job["implementation_hash"] != row["implementation_hash"] {
                continue;
            }
            if !passed {
                row["status"] = json!("UNKNOWN");
                row["reason"] = json!("unproved_record_result");
                row["certificate_replayed"] = json!(false);
                row["specification"] = json!("UNKNOWN");
                if let Some(obj) = row.as_object_mut() {
                    obj.remove("checked_certificate");
                    obj.remove("certificate_evidence");
                }
                break;
            }
            if job["contract_hash"] == row["contract_hash"] {
                row["specification"] = json!("UNIQUE");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_case_path_traversal_uses_an_active_path_not_a_global_visited_set() {
        let mut package = Package::empty(llmlang_spg::Manifest {
            language_version: llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
            language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
            dependencies: BTreeMap::new(),
        })
        .as_unified_profile()
        .unwrap();
        // Exercise the declaration walker in isolation. Test pins are local
        // keys so we can also give the walker a deliberately cyclic graph.
        let depth = 2048;
        let table = package.tables.get_mut("structures").unwrap();
        let declaration = |fields: Value| {
            json!({"canonical_declaration":{
                "name":"example.Node","fields":fields,"parents":[],"copy_policy":"copyable"
            }})
        };
        let child =
            |name: &str, i: usize| json!({"name":name,"type":{"struct_impl_hash":i.to_string()}});
        for i in 1..depth {
            table.insert(i.to_string(), declaration(json!([child("next", i + 1)])));
        }
        table.insert(
            "0".into(),
            declaration(json!([child("first", 1), child("second", 1)])),
        );
        table.insert(
            depth.to_string(),
            declaration(
                json!([{"name":"data","type":{"fixed_array":{"element":"U8","length":2}}}]),
            ),
        );
        let root = json!({"struct_impl_hash":"0"});
        let shape = Shape::resolve(&package, &root).unwrap();
        assert_eq!(shape.fields.len(), 4);
        let mut fields = Map::new();
        for prefix in ["first", "second"] {
            for i in 0..2 {
                fields.insert(
                    format!("{prefix}.{}data[{i}]", "next.".repeat(depth - 1)),
                    json!(i),
                );
            }
        }
        let mut args = vec![];
        shape.append(&json!({"record":fields}), &mut args).unwrap();
        assert_eq!(args, vec![json!(0), json!(1), json!(0), json!(1)]);
        package
            .tables
            .get_mut("structures")
            .unwrap()
            .insert(depth.to_string(), declaration(json!([child("back", 0)])));
        assert!(Shape::resolve(&package, &root).is_err());
    }

    #[test]
    fn record_case_tags_survive_nested_path_normalization() {
        let input = json!({"args":[{"some":{"record":{"parent":{"choice":{"err":{"record":{"data":[0,1]}}}}}}}],
            "expect":{"ok":{"record":{"child.ok":true}}}});
        let flat = json!({"args":[{"some":{"record":{"parent.choice":{"err":{"record":{"data[0]":0,"data[1]":1}}}}}}],
            "expect":{"ok":{"record":{"child.ok":true}}}});
        assert_eq!(normalize(&input).unwrap(), flat);
        assert_eq!(normalize(&flat).unwrap(), flat);
    }

    #[test]
    fn record_case_only_inactive_leaves_can_be_absent() {
        let mut shape = Shape::default();
        let ty = sum_field("Result<Option<I32>,Bool>").unwrap();
        shape.branch("field", &ty, &mut vec![], &mut 65536).unwrap();
        let values = [
            json!({"ok":{"some":0}}),
            json!({"ok":{"none":true}}),
            json!({"err":false}),
        ];
        let mut seen = BTreeSet::new();
        for field in values {
            let mut args = vec![];
            shape
                .append(&json!({"record":{"field":field}}), &mut args)
                .unwrap();
            assert_eq!(args.len(), 4);
            assert!(seen.insert(json!(args).to_string()));
        }
        for value in [
            json!({"record":{}}),
            json!({"record":{"field":{"ok":0}}}),
            json!({"record":{"field":{"err":1}}}),
        ] {
            assert!(shape.append(&value, &mut vec![]).is_err());
        }
    }

    #[test]
    fn record_case_nested_array_and_path_forms_agree_and_cannot_overlap() {
        let input = json!({"args":[{"record":{"child":{"bytes":[0,255]}}}],"expect":{"ok":true}});
        let flat = json!({"args":[{"record":{"child.bytes[0]":0,"child.bytes[1]":255}}],"expect":{"ok":true}});
        assert_eq!(normalize(&input).unwrap(), flat);
        let mut invalid = input;
        invalid["args"][0]["record"]["child.bytes[0]"] = json!(1);
        assert!(normalize(&invalid).is_err());
    }
}
