//! Replay a finite signed lookup certificate against an immutable resolved SPG.
//! The producer uses syn. The checker below evaluates a smaller grammar directly.
use super::super::{bounded_index, native, proof_receipts::digest, Package};
use serde_json::{json, Value};

use crate::Server;
use std::collections::{BTreeMap, BTreeSet};

mod scalar;
const MODEL: &str = "signed-byte-index/5";

fn subject(package: &Package, implementation: &str) -> Option<Value> {
    if package.manifest.language_version != llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION {
        return None;
    }
    let function = package.tables["functions"].get(implementation)?;
    let signature = package.function_signature(function).ok()?.typed;
    let [input, position] = signature["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let slice = input["name"].as_str()?;
    let request = position["name"].as_str()?;
    if llmlang_spg::is_c_import(function)
        || signature
            != json!({
                "parameters":[{"name":slice,"type":"ByteSlice"},{"name":request,"type":"I64"}],
                "result":"I64"
            })
        || [slice, request].iter().any(|n| {
            // The result binder is implicit. Qualified calls are resolved
            // separately and cannot reserve an unqualified value name.
            *n == "result"
                || llmlang_spg::canonical_ast::binding_ident(n).is_none()
        })
    {
        return None;
    }
    let contract = function["provided_contract_hash"].as_str()?;
    let mut bindings = BTreeMap::new();
    let mut local = Vec::new();
    for binding in package.tables["bindings"].values() {
        let interface = binding["interface_hash"].as_str()?;
        let public = package.tables["interfaces"].get(interface)?;
        local.push(public["name"].as_str()?);
        if binding["impl_hash"] != implementation {
            continue;
        }
        if public["public_contract_hash"] != contract
            || bindings.insert(interface, binding).is_some()
        {
            return None;
        }
    }
    if !native::direct_collection_operation(
        native::SLICE_LEN,
        &package.manifest.language_version,
        local.into_iter(),
    ) {
        return None;
    }
    if bindings.is_empty() {
        return None;
    }
    let mut domain = scalar::Domain::default();
    let mut requires = Vec::new();
    let mut result = None;
    let mut budget = super::MAX_SOURCE_BYTES;
    for rule in package.tables["contract_rules"]
        .values()
        .filter(|r| r["contract_hash"] == contract)
    {
        if !rule["check_boundary"].is_null() {
            return None;
        }
        let text = rule["predicate"].as_str()?;
        let pin = rule["rule_hash"].as_str()?;
        match rule["kind"].as_str()? {
            "requires" => {
                budget = budget.checked_sub(text.len())?;
                requires.push((!domain.require(text, slice, request)?, pin));
            }
            "ensures" if result.is_none() => result = Some((pin, text)),
            _ => return None,
        }
    }
    let cap = domain.cap()?;
    if !(1..=bounded_index::MAX_LENGTH).contains(&cap) {
        return None;
    }
    requires.sort_unstable();
    let mut pins: Vec<_> = requires.into_iter().map(|(_, pin)| pin).collect();
    let (result_rule, predicate) = result?;
    pins.push(result_rule);
    Some(json!({
        "parameters":[slice,request],"predicate":predicate,
        "model":MODEL, "implementation":implementation, "bindings":bindings,
        "contract":contract, "rules":pins, "cap":cap,
        "language_version":package.manifest.language_version,
        "registry":package.manifest.language_component_registry_digest,
        "body":function["canonical_body"],
        "signature":function["function_signature_hash"],
    }))
}

fn replay(statement: &Value, proof: &Value) -> Option<bool> {
    let cap = statement["cap"].as_u64()?;
    if statement["model"] != MODEL
        || !(1..=bounded_index::MAX_LENGTH).contains(&cap)
        || proof["subject"] != digest(statement.clone())?
    {
        return None;
    }
    let [slice, request] = statement["parameters"].as_array()?.as_slice() else {
        return None;
    };
    let (slice, request) = (slice.as_str()?, request.as_str()?);
    let body = scalar::Program::parse(statement["body"].as_str()?, slice, request, false)?;
    let contract = scalar::Program::parse(statement["predicate"].as_str()?, slice, request, true)?;
    let mut expected = Vec::new();
    let mut proved = true;
    for n in 1..=i64::try_from(cap).ok()? {
        for i in 0..n {
            // The producer traces the origin through immutable copies and
            // lossless casts. Independently require the load to execute at
            // that exact index for every byte. A redirect cannot discharge it.
            let (slot, base) = body.run(n, i, 0)?;
            expected.push(json!([n, i, slot, slot, base]));
            for byte in 0..=u8::MAX {
                let (actual, value) = body.run(n, i, byte)?;
                let (wanted, result) = contract.run(n, i, byte)?;
                // A shared abstract byte is sound only after address equality.
                proved &= actual == slot && slot == i && wanted == i && value == result;
            }
        }
    }
    if proof
        != &json!({"subject":proof["subject"],"rows":expected,"depends_on":"computed_in_range"})
    {
        return None;
    }
    Some(proved)
}

pub(super) fn job(
    package: &Package,
    implementation: &str,
    role: &Value,
    rules: &[&Value],
    catalog: Option<&native::Catalog>,
) -> Option<Value> {
    let statement = subject(package, implementation)?;
    let contract = &statement["contract"];
    let body = json!({"kind":"body_conformance","contract_hash":contract});
    if role != &body {
        let interface = role["interface_hash"].as_str()?;
        if !statement["bindings"].as_object()?.contains_key(interface)
            || role
                != &json!({"kind":"public_refinement","contract_hash":contract,"interface_hash":interface})
        {
            return None;
        }
    }
    let witness = bounded_index::check(package, implementation, &body, rules, catalog)?;
    if witness["bounds"]["holds"] != true
        || witness["selection"]["holds"] != true
        || witness["rules"] != statement["rules"]
        || witness["cap"] != statement["cap"]
    {
        return None;
    }
    let rows: Vec<_> = witness["cases"]
        .as_array()?
        .iter()
        .map(|r| {
            json!([
                r["length"],
                r["requested"],
                r["computed"],
                r["loaded_slot"],
                r["result_base"]
            ])
        })
        .collect();
    let proof = json!({"subject":digest(statement.clone())?, "rows":rows,
                       "depends_on":"computed_in_range"});
    if !replay(&statement, &proof)? {
        return None;
    }
    let mut job = role.clone();
    job["implementation_hash"] = json!(implementation);
    job["rule_hash"] = statement["rules"].as_array()?.last()?.clone();
    job["index_proof"] = proof;
    Some(job)
}

// Compare the planned subjects with the complete received roster before
// marking any role. The bindings themselves come from the resolved graph.
pub(super) fn validate(
    server: &Server,
    package: &Package,
    subjects: &BTreeSet<String>,
    jobs: &[Value],
) -> Option<()> {
    // ADR-069 separates proof inputs from premise evidence. The server
    // already admitted the linked graph. Recheck only the catalogs visible
    // to this owner. Unrelated snapshots do not enter the query.
    for (name, version) in &package.manifest.dependencies {
        let (_, provider) = server.dependency(name, version).ok()?;
        if !native::slice_len_is_intrinsic(
            &package.manifest.language_version,
            &Server::native_catalog(provider).ok()?,
        ) {
            return None;
        }
    }
    validate_groups(subjects, jobs, |id| subject(package, id))
}

fn validate_groups(
    subjects: &BTreeSet<String>,
    jobs: &[Value],
    resolve: impl Fn(&str) -> Option<Value>,
) -> Option<()> {
    let mut groups = BTreeMap::<&str, Vec<&Value>>::new();
    for job in jobs {
        let id = job["implementation_hash"].as_str()?;
        if job.get("index_proof").is_some() {
            if !subjects.contains(id) {
                return None;
            }
            groups.entry(id).or_default().push(job);
        } else if subjects.contains(id)
            && matches!(
                job["kind"].as_str(),
                Some("body_conformance" | "public_refinement")
            )
        {
            return None;
        }
    }
    for id in subjects {
        let group = groups.remove(id.as_str())?;
        let statement = resolve(id)?;
        let proof = &group.first()?["index_proof"];
        if statement["implementation"] != *id || !replay(&statement, proof)? {
            return None;
        }
        let body = json!({"kind":"body_conformance","contract_hash":statement["contract"],
            "implementation_hash":id,"rule_hash":statement["rules"].as_array()?.last()?,"index_proof":proof});
        let mut need_body = true;
        let mut interfaces: BTreeSet<_> = statement["bindings"]
            .as_object()?
            .keys()
            .map(String::as_str)
            .collect();
        for job in group {
            if job == &body && need_body {
                need_body = false;
            } else {
                let interface = job["interface_hash"].as_str()?;
                if !interfaces.remove(interface) {
                    return None;
                }
                let mut public = body.clone();
                public["kind"] = json!("public_refinement");
                public["interface_hash"] = json!(interface);
                if job != &public {
                    return None;
                }
            }
        }
        if need_body || !interfaces.is_empty() {
            return None;
        }
    }
    groups.is_empty().then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(term: &str) -> (Value, Value) {
        let body = format!("{{\n    let length = slice::len(bytes);\n    if length > 2usize || i < 0 || i >= (length as I64) {{ return -1; }}\n    let index = {term};\n    if index < 0 || index >= (length as I64) {{ return -2; }}\n    let value = bytes[index as Usize];\n    return 256 * index + (value as I64);\n}}");
        let query = json!({"model":MODEL,"registry":"registry","language_version":"edition","parameters":["bytes","i"],"predicate":"result == 256 * i + (bytes[i] as I64)","cap":2,"body":body,"bindings":{"api":"original"},"rules":["a","b","c"]});
        let proof = json!({"subject":digest(query.clone()).unwrap(),"depends_on":"computed_in_range",
            "rows":[[1,0,0,0,0],[2,0,0,0,0],[2,1,1,1,256]]});
        (query, proof)
    }

    #[test]
    fn stale_and_corrupt() {
        let (query, proof) = pair("i + 2 - 2");
        assert_eq!(replay(&query, &proof), Some(true));
        for name in [
            "bindings",
            "registry",
            "language_version",
            "body",
            "rules",
            "cap",
            "parameters",
            "predicate",
            "model",
        ] {
            let mut bad = query.clone();
            bad[name] = json!("changed");
            assert_eq!(replay(&bad, &proof), None);
        }
        for name in ["subject", "depends_on", "rows"] {
            let mut bad = proof.clone();
            bad[name] = Value::Null;
            assert_eq!(replay(&query, &bad), None);
        }
        let mut bad = proof.clone();
        bad["rows"][2][3] = json!(0);
        assert_eq!(replay(&query, &bad), None);
    }

    #[test]
    fn reject_false_or_undefined_terms() {
        let (q, mut p) = pair("i - i");
        assert_eq!(replay(&q, &p), None);
        p["rows"][2] = json!([2, 1, 0, 0, 0]);
        assert_eq!(replay(&q, &p), Some(false));
        let (q, p) = pair("i + 9223372036854775807");
        assert_eq!(replay(&q, &p), None);
        let (q, p) = pair("9223372036854775807 + 1 - 1");
        assert_eq!(replay(&q, &p), None);
        let (q, p) = pair("(length as I64) - ((length as I64) - (i + 0))");
        assert_eq!(replay(&q, &p), Some(true));
    }

    #[test]
    fn independently_replay_the_program_and_its_contract() {
        let source="{let offset = rank * 1; let item = data[offset as Usize]; return (item as I64) + offset * 9;}";
        let (mut q, mut p) = pair("i");
        q["parameters"] = json!(["data", "rank"]);
        q["predicate"] = json!("result == 9 * rank + (data[rank] as I64)");
        p["rows"][2][4] = json!(9);
        for (body, valid) in [
            (source.to_owned(), true),
            (source.replace("item as I64", "item as I64 * 2"), false),
            (source.replace("rank * 1", "rank - rank"), false),
            (
                source.replace("let item", "if rank == 1 { return 9; } let item"),
                false,
            ),
            (
                source.replace("let item", "let unused = data[offset as Usize]; let item"),
                false,
            ),
            (
                source.replace("let item", "let offset = 0; let item"),
                false,
            ),
            (source.replace("let item", "#[cfg(any())] let item"), false),
            (source.replace("rank * 1", &"(".repeat(60)), false),
        ] {
            q["body"] = json!(body);
            p["subject"] = json!(digest(q.clone()).unwrap());
            assert_eq!(replay(&q, &p) == Some(true), valid, "{body}");
        }
    }
    #[test]
    fn identities_and_roles_cannot_be_dropped_or_exchanged() {
        let mut jobs = Vec::new();
        let mut statements = BTreeMap::new();
        for id in ["left", "right"] {
            let (mut q, mut p) = pair("i");
            q["implementation"] = json!(id);
            q["contract"] = json!("same");
            let api = format!("{id}_api");
            q["bindings"] = json!({&api:id});
            p["subject"] = json!(digest(q.clone()).unwrap());
            statements.insert(id.to_owned(), q);
            let mut job = json!({"kind":"body_conformance","contract_hash":"same","implementation_hash":id,
                "rule_hash":"c","index_proof":p});
            jobs.push(job.clone());
            job["kind"] = json!("public_refinement");
            job["interface_hash"] = json!(api);
            jobs.push(job);
        }
        let subjects = statements.keys().cloned().collect();
        let valid = |rows: &[Value]| {
            validate_groups(&subjects, rows, |id| statements.get(id).cloned()).is_some()
        };
        jobs.reverse();
        assert!(valid(&jobs));
        assert!(!valid(&jobs[2..]));
        assert!(!valid(&jobs[..3]));
        let mut altered = jobs.clone();
        altered[0] = jobs[1].clone();
        assert!(!valid(&altered));
        let mut altered = jobs.clone();
        altered[0]["interface_hash"] = jobs[2]["interface_hash"].clone();
        assert!(!valid(&altered));
        for j in 0..2 {
            jobs[j]["index_proof"] = jobs[j + 2]["index_proof"].clone();
        }
        assert!(!valid(&jobs));
    }
}
