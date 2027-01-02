//! Failure-only replay of a single ordinary bodyless scalar call.
//! The provider selection and refinement gate remains separate. Never use the
//! selected implementation or a stronger replacement guarantee as a premise.
use super::*;
use crate::{contract_frontend, scalar_backend};

// Rebuild from the current request rather than accepting an alias or a
// declaration from a different projection. An observer exposes only its
// declared scalar slots and retains the exact interface as its marker.
pub(super) fn authenticate(package: &Value, declaration: &Value) -> WitnessResult<()> {
    let tables = &package["tables"];
    let key = declaration["interface_hash"]
        .as_str()
        .ok_or("missing interface")?;
    let pin = declaration["required_contract_hash"]
        .as_str()
        .ok_or("missing requirement")?;
    let interface = &tables["interfaces"][key];
    let hash = llmlang_spg::semantic_identity::interface_hash(
        interface["name"].as_str().ok_or("missing interface name")?,
        pin,
        interface["function_signature_hash"]
            .as_str()
            .ok_or("missing prototype")?,
    )
    .map_err(|e| e.to_string())?;
    if key != hash
        || interface["public_contract_hash"] != pin
        || &tables["package_declarations"][key] != declaration
        || tables["contracts"][pin]["contract_kind"] != "function"
    {
        return Err("stale forwarded interface".into());
    }
    let signature = &declaration["typed_signature"];
    let (params, result) = scalar_backend::signature(signature).map_err(|e| e.message)?;
    let rules = tables["contract_rules"]
        .as_object()
        .ok_or("missing required rules")?
        .values()
        .filter(|r| r["contract_hash"] == pin)
        .collect::<Vec<_>>();
    let raw = scalar_backend::clauses(&rules, &params, result).map_err(|e| e.message)?;
    let ir = contract_frontend::compile(&raw).map_err(|e| e.message)?.ir;
    let mut expected = boogie_lower::public_declaration(&package["manifest"], key, pin, signature, &ir)
        .map_err(|e| e.message)?;
    if declaration.get("observer_interface").is_some() {
        expected["observer_interface"] = json!(key);
    }
    if expected != *declaration {
        return Err("changed forwarded declaration".into());
    }
    Ok(())
}

// Derive a concrete successful value from an explicit result == parameter
// clause. This is a contract counterexample only. Check every public clause
// independently before reporting it, even when the equality is conjunctive.
fn projected_result(public: &Value, inputs: &Map<String, Value>) -> Option<Value> {
    for term in public["ensures"].as_array()? {
        if term["op"] != "==" {
            continue;
        }
        let [left, right] = term["args"].as_array()?.as_slice() else {
            return None;
        };
        for (result, slot) in [(left, right), (right, left)] {
            if result["op"] == "variable" && result["name"] == "result" && slot["op"] == "variable"
            {
                return inputs.get(slot["name"].as_str()?).cloned();
            }
        }
    }
    None
}

pub(super) fn replay(
    replayer: &Replayer<'_>,
    name: &str,
    failed_pre: Option<&str>,
    arguments: &Map<String, Value>,
    completed: &[String],
    row: &mut Value,
) -> WitnessResult<bool> {
    let function = &replayer.program["functions"][name];
    let body = &function["body"];
    let call = &body[0][1];
    if body.as_array().map(Vec::len) != Some(1)
        || body[0][0] != "return"
        || call[0] != "call"
        || !call[2]
            .as_array()
            .is_some_and(|a| a.len() >= 2 && a.iter().all(|v| v[0] == "var"))
    {
        return Ok(false);
    }
    let callee = call[1].as_str().ok_or("missing forwarded callee")?;
    let declaration = &replayer.contracts[callee];
    let Some(identity) = declaration["declaration_identity"].as_str() else {
        return Ok(false);
    };
    // Projected calls may have unused private parameters in the caller.
    // Their dedicated replayer checks each omitted symbol for actual use.
    if declaration.get("nominal_interface").is_some()
        || declaration.get("observer_interface").is_some()
        || declaration["typed_signature"]["params"]
            .as_array()
            .is_none_or(|p| {
                p.iter().any(|v| {
                    !matches!(
                        v[1].as_str(),
                        Some("i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64")
                    )
                })
            })
    {
        return Ok(false);
    }
    if callee != format!("interface_{identity}")
        || !replayer.program["functions"][callee].is_null()
        || failed_pre.is_some_and(|id| id != callee)
        || !completed.is_empty()
    {
        return Err("incomplete or mismatched forwarded model".into());
    }
    authenticate(replayer.package, declaration)?;
    let values =
        scalar_replay::first_public_call(replayer.program, name, arguments, callee, identity)?;
    let public = &declaration["public"]["ir"];
    let (params, result) =
        scalar_backend::signature(&declaration["typed_signature"]).map_err(|e| e.message)?;
    let (low, high) = integer_type(result).ok_or("expected integer return")?;
    if result == "usize" || function["result"] != result || params.len() != values.len() {
        return Err("changed forwarded signature".into());
    }
    let mut inputs = Map::new();
    for ((param, kind), (v, t)) in params.iter().zip(values) {
        if kind != &t || inputs.insert((*param).into(), v).is_some() {
            return Err("changed forwarded input".into());
        }
    }
    let reached = json!({"callee":callee,"arguments":inputs,"interface_hash":declaration["interface_hash"],"required_contract_hash":declaration["required_contract_hash"]});
    let allowed = holds(&public["requires"], &inputs)?;
    if failed_pre.is_some() {
        if !allowed {
            row["kind"] = json!("callee-precondition");
            row["forwarded_slots"] = call[2].clone();
            row["invalid_call"] = reached;
            row["status"] = json!("confirmed-contract");
        }
        return Ok(true);
    }
    if !allowed {
        return Err("public precondition prevents outcome replay".into());
    }
    let value =
        projected_result(public, &inputs).ok_or("missing explicit forwarded return equality")?;
    if !number(&value).is_some_and(|n| (low..=high).contains(&n)) {
        return Err("forwarded value outside result range".into());
    }
    let outcome = json!({"value":value,"error":null});
    if admits(public, &inputs, &outcome)?
        && !admits(
            &replayer.contracts[name]["provided"]["ir"],
            arguments,
            &outcome,
        )?
    {
        row["kind"] = json!("body-postcondition");
        row["forwarded_slots"] = call[2].clone();
        row["public_call"] = reached;
        row["contract_outcome"] = outcome;
        row["status"] = json!("confirmed-contract");
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retained_tail_requires_explicit_typed_inputs_and_exact_declaration() {
        let manifest =
            json!({"language_version":"2.5.8.1.1","language_component_registry_digest":"unit"});
        let pin = "1".repeat(64);
        let prototype = "2".repeat(64);
        let interface =
            llmlang_spg::semantic_identity::interface_hash("pairs.pick", &pin, &prototype).unwrap();
        let signature = json!({"params":[["x","u32"],["y","u32"]],"result":"u32"});
        let ir=contract_frontend::compile(&json!({"parameters":[["x","U32"],["y","U32"]],"returns":"U32","requires":["x > y"],"ensures":["result == x"],"errors":{}})).unwrap().ir;
        let declaration =
            boogie_lower::public_declaration(&manifest, &interface, &pin, &signature, &ir).unwrap();
        let identity = declaration["declaration_identity"].as_str().unwrap();
        let callee = format!("interface_{identity}");
        let mut package = json!({"manifest":manifest,"tables":{"contract_rules":{
          "a":{"kind":"requires","contract_hash":pin,"predicate":"x > y"},
          "b":{"kind":"ensures","contract_hash":pin,"predicate":"result == x"}
        }}});
        package["tables"]["interfaces"][&interface] = json!({"name":"pairs.pick","function_signature_hash":prototype,"public_contract_hash":pin});
        package["tables"]["contracts"][&pin] = json!({"contract_kind":"function"});
        package["tables"]["package_declarations"][&interface] = declaration.clone();
        let mut contracts = json!({"caller":{"provided":{"ir":ir}}});
        contracts["caller"]["provided"]["ir"]["requires"] = json!([]);
        contracts[&callee] = declaration.clone();
        let program = json!({"schema":"llmlang-spg/v1","functions":{"caller":{
            "params":signature["params"],"result":"u32",
            "body":[["return",["call",callee,[["var","y"],["var","x"]],identity]]]
        }}});
        let run = |pkg: &Value, prog: &Value, cs: &Value, msg: &str, x: &str, y: &str| {
            Replayer {
                package: pkg,
                program: prog,
                contracts: cs,
                error_tags: BTreeMap::new(),
            }
            .witness(
                "caller",
                "body",
                msg,
                &format!("*** STATE <initial>\n  arg_0 -> {x}\n  arg_1 -> {y}\n*** END_STATE\n"),
            )
        };
        let w = run(&package, &program, &contracts, "", "0", "4294967295");
        assert_eq!(w["status"], "confirmed-contract", "{w}");
        assert_eq!(w["contract_outcome"]["value"], 4294967295u64);
        assert!(w.get("observed_outcome").is_none());
        let pre = format!("{}{callee}", boogie_lower::CALL_REQUIREMENT);
        assert_eq!(
            run(&package, &program, &contracts, &pre, "9", "1")["status"],
            "confirmed-contract"
        );
        for (message, x, y) in [
            ("", "1", "0"),
            ("", "1", ""),
            ("", "1", "4294967296"),
            ("", "-1", "2"),
            (&pre, "1", "9"),
            ("", "1", "2\n  arg_0 -> 1"),
        ] {
            assert_eq!(
                run(&package, &program, &contracts, message, x, y)["status"],
                "unconfirmed"
            );
        }
        for path in ["/function_signature_hash", "/public_contract_hash", "/name"] {
            let mut bad = package.clone();
            *bad["tables"]["interfaces"][&interface]
                .pointer_mut(path)
                .unwrap() = json!("3".repeat(64));
            assert_eq!(
                run(&bad, &program, &contracts, "", "0", "2")["status"],
                "unconfirmed"
            );
        }
        let mut stale = program.clone();
        stale["functions"]["caller"]["body"][0][1][3] = json!("stale");
        assert_eq!(
            run(&package, &stale, &contracts, "", "0", "2")["status"],
            "unconfirmed"
        );
        // A hidden sum tag can be absent from the model only when the
        // public call and the caller's contract do not depend on it.
        let mut observer = contracts.clone();
        observer[&callee]["observer_interface"] = json!(interface);
        let mut tagged = program.clone();
        tagged["functions"]["caller"]["params"].as_array_mut().unwrap()
            .push(json!(["tag", "bool"]));
        let mut projected = package.clone();
        projected["tables"]["package_declarations"][&interface] = observer[&callee].clone();
        let replay = |pkg: &Value, y| run(pkg, &tagged, &observer, "", "0", y);
        let model = "2\n  arg_2 -> ";
        let w = replay(&projected, model);
        assert_eq!(w["status"], "confirmed-contract", "{w}");
        assert_eq!(w["permitted_call"]["outcome"]["value"], 2);
        assert_eq!(w["completed_model_symbols"], json!(["arg_2"]));
        assert_eq!(replay(&projected, "\n  arg_2 -> ")["status"], "unconfirmed");
        assert_eq!(replay(&package, model)["status"], "unconfirmed");
        let mut altered = contracts.clone();
        altered[&callee]["public"]["ir"]["requires"] = json!([]);
        package["tables"]["package_declarations"][&interface] = altered[&callee].clone();
        assert_eq!(
            run(&package, &program, &altered, "", "0", "2")["status"],
            "unconfirmed"
        );
    }
}
