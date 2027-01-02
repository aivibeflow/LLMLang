//! Test-only ADR-073 logical forwarding probe. No executable binding or verdict.
use super::{check_exact_function_contract, invalid, Package, Result};
use crate::{boogie_lower, contract_frontend, scalar_backend, scalar_frontend, validation};
use llmlang_spg::{semantic_identity::UnifiedInterface, unified_imports::{from_rows, ForeignDeclaration}};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn lower(
    package: &Package, interface: &str, assumed: Option<&str>, required: &str, arguments: Value,
) -> Result<Value> {
    let pin = assumed.ok_or_else(|| invalid("missing external assumption"))?;
    let source = package.foreign_function_source(pin).map_err(validation)?;
    let row = &package.tables["functions"][pin];
    let foreign = ForeignDeclaration::from_body(&row["canonical_body"]).map_err(validation)?;
    let imports = from_rows(&package.tables["imports"], false).map_err(validation)?;
    foreign.resolve(&imports).map_err(validation)?;
    let api = package.tables["interfaces"].get(interface).ok_or_else(|| invalid("missing requirement"))?;
    let api = UnifiedInterface::from_row(interface, api).map_err(validation)?;
    if row["function_signature_hash"] != api.function_signature_hash
        || api.public_contract_hash != required || source.provided_contract != required
    {
        return Err(invalid("external declaration differs from requirement"));
    }
    check_exact_function_contract(package, required)?;
    // Recompile the exact staged rules. Never discard effects or erase explicit safety.
    let signature = package.function_signature(row).map_err(validation)?
        .into_unified_scalar().map_err(validation)?.typed;
    let rules: Vec<_> = package.tables["contract_rules"].values()
        .filter(|r| r["contract_hash"] == required).collect();
    if rules.is_empty() || rules.iter().any(|r| !matches!(r["kind"].as_str(),
        Some("requires" | "ensures" | "error_guard" | "error_declaration"))) {
        return Err(invalid("expected scalar contract rules only"));
    }
    let (params, result) = scalar_backend::signature(&signature)?;
    let typed = contract_frontend::compile(&scalar_backend::clauses(&rules, &params, result)?)?;
    let manifest = json!(package.manifest);
    let declaration = boogie_lower::public_declaration(&manifest, interface, required, &signature, &typed.ir)?;
    let identity = &declaration["declaration_identity"];
    let assumption = json!({
        "status":"ASSUMED", "declaration_identity":identity, "interface_hash":interface,
        "external_impl_hash":pin, "function_signature_hash":api.function_signature_hash,
        "required_contract_hash":required, "typed_contract_hash":typed.hash, "arch":source.arch, "os":source.os,
    });
    // Only a scalar action for VC generation. Never insert a caller into the package.
    let caller = json!({"typed_signature":signature, "platform_premises":[assumption],
        "canonical_body":[["return", {"package_call":{
            "required_interface_hash":interface, "required_contract_hash":required
        }, "arguments":arguments}]]});
    let program = scalar_frontend::compile(
        &BTreeMap::from([("forward", &caller)]),
        &BTreeMap::from([(("forward", required), "forward".into())]),
        &BTreeMap::from([("forward".into(), typed.hash.clone())]),
        &json!({(interface):declaration}),
    )?;
    let goal = json!({"hash":typed.hash,"ir":typed.ir});
    let alias = format!("interface_{}", identity.as_str().unwrap());
    let contracts = json!({"forward":{"provided":goal,"public":goal}, (alias):declaration});
    boogie_lower::lower(&program, &contracts, &manifest, &crate::proof_derivations::Derivations::uncached())
}

pub(super) fn check_forwarding(
    package: &Package, interface: &str, guarded: &str, required: &str, original: &str,
) {
    let args = json!([["var","left"],["var","right"]]);
    let probe = |pin, args| lower(package, interface, pin, required, args);
    let prepared = probe(Some(guarded), args.clone()).unwrap();
    assert_eq!(prepared["checks"].as_array().unwrap().len(), 1);
    assert_eq!(prepared["checks"][0]["function"], "forward");
    assert!(prepared["contract_only"]["forward"].is_null());
    let inputs = &prepared["proof_inputs"]["forward"];
    let premise = &inputs[4][0];
    assert_eq!(premise["status"], "ASSUMED");
    assert_eq!(premise["external_impl_hash"], guarded);
    assert_eq!(premise["interface_hash"], interface);
    assert_eq!(premise["function_signature_hash"], package.tables["functions"][guarded]["function_signature_hash"]);
    assert_eq!(premise["required_contract_hash"], required);
    assert_eq!(premise["typed_contract_hash"], inputs[5]["provided"]["hash"]);
    let alias = format!("interface_{}", premise["declaration_identity"].as_str().unwrap());
    let source = prepared["source"].as_str().unwrap();
    let check = format!("{}{}\"}} ((arg_0 >= 0));", boogie_lower::CALL_REQUIREMENT, alias);
    let call = format!(":= required_body_{alias}(arg_0, arg_1);");
    assert!(source.find(&check).unwrap() < source.find(&call).unwrap());
    let declaration = inputs.as_array().unwrap().last().unwrap()[0].as_str().unwrap();
    assert!(declaration.contains(&format!("procedure required_body_{alias}(")));
    assert!(declaration.contains("result_error == 0") && declaration.contains("result_value == (arg_0 + arg_1)"));
    assert!(declaration.contains("result_error == 1 &&"));
    let swapped = probe(Some(guarded), json!([["var","right"],["var","left"]])).unwrap();
    assert!(swapped["source"].as_str().unwrap().contains(&check.replace("arg_0", "arg_1")));
    assert!(probe(None, args.clone()).is_err());
    assert!(probe(Some(original), args.clone()).is_err());
    assert!(probe(Some(guarded), json!([["var","left"]])).is_err());
    assert!(lower(package, interface, Some(guarded), "", args.clone()).is_err());
    let mut missing = package.clone();
    missing.tables.get_mut("functions").unwrap().remove(guarded);
    assert!(lower(&missing, interface, Some(guarded), required, args.clone()).is_err());
    let mut forged = package.clone();
    forged.tables.get_mut("interfaces").unwrap().get_mut(interface).unwrap()["function_signature_hash"] = Value::Null;
    assert!(lower(&forged, interface, Some(guarded), required, args.clone()).is_err());
    let mut absent = package.clone();
    absent.tables.get_mut("contracts").unwrap().remove(required);
    assert!(lower(&absent, interface, Some(guarded), required, args.clone()).is_err());
    let mut incomplete = package.clone();
    incomplete.tables.get_mut("contract_rules").unwrap()
        .retain(|_, r| r["contract_hash"] != required || r["kind"] != "requires");
    assert!(lower(&incomplete, interface, Some(guarded), required, args).is_err());
}
