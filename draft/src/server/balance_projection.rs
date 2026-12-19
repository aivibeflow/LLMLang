//! U018. The balance guard calls a private scalar helper on the nonzero path.
//! Keep the original direct pins and the owner's verification context intact.
use super::{
    callable_source, changes, native, obligations, scalar_source, unified_source, validation, Package,
    Result, Server,
};
use llmlang_spg::canonical_ast::{
    project_scalar_ir_with_calls, scalar_signature_from_row, ScalarCallableForm,
    ScalarType::{Bool, U64},
    AST_ENCODING_VERSION,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/0010-balance-transfer");
const CALLER: &str = "3f1cb476211d4d615cc7407fad48364c796fc0c7a4db50c03d2ca97fab13acd4";

fn private<'a>(package: &'a Package, id: &str) -> Result<&'a Value> {
    let row = package.tables["functions"].get(id).ok_or_else(|| validation("missing balance helper"))?;
    let contract = row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing contract"))?;
    changes::check_exact_function_contract(package, contract)?;
    native::check_direct_target(row)?;
    let signature = package.function_signature(row).map_err(validation)?;
    // Both helpers have the ordinary checked-error boundary. A guard against
    // zero does not change it into the total_scalar callable form.
    if row["impl_hash"] != id
        || package.tables["bindings"].values().any(|binding| binding["impl_hash"] == id)
        || !scalar_source::supported_signature(package, row)
        || scalar_source::is_total_source(package, row)
        || scalar_source::is_overflow_option(package, row)
        || changes::function_identity(&signature.typed, &row["canonical_body"], contract, ("", ""))? != id
    {
        return Err(validation("unexpected balance helper identity or callable form"));
    }
    Ok(row)
}

fn project(package: &Package) -> Result<(String, String)> {
    let caller = private(package, CALLER)?;
    let (ir, premises) = scalar_source::proof_body(package, caller)?;
    let mut pins = BTreeSet::new();
    obligations::collect_pins(&ir, &mut pins);
    let call = pins
        .first()
        .filter(|_| pins.len() == 1)
        .ok_or_else(|| validation("expected one direct balance call"))?;
    let callee = private(package, &call.callee_impl_hash)?;
    let signature =
        caller["function_signature_hash"].as_str().ok_or_else(|| validation("missing signature"))?;
    let shape =
        scalar_signature_from_row(&package.manifest, signature, &package.tables["function_signatures"])
            .map_err(validation)?;
    let params = [
        ("source".into(), U64),
        ("destination".into(), U64),
        ("amount".into(), U64),
        ("recipient".into(), Bool),
    ];
    if callee["function_signature_hash"] != signature
        || callee["provided_contract_hash"] != call.required_contract_hash
        || scalar_source::proof_signature(package, caller).map_err(validation)?.typed
            != json!({"params":params,"result":"u64"})
        || !premises.is_empty()
    {
        return Err(validation("unexpected balance call prototype, contract or premises"));
    }
    let calls = BTreeMap::from([(CALLER.to_owned(), pins.clone())]);
    let stored: BTreeMap<_, _> = package.tables["verification_obligations"]
        .iter()
        .filter(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == CALLER)
        .map(|(key, row)| (key.clone(), row.clone()))
        .collect();
    if obligations::rows(package, &calls)? != stored {
        return Err(validation("balance call differs from the original obligation"));
    }
    let catalog =
        BTreeMap::from([((call.callee_impl_hash.clone(), call.required_contract_hash.clone()), shape)]);
    let historical = project_scalar_ir_with_calls(&params, U64, &ir, &catalog).map_err(validation)?;
    let source = caller["canonical_body"].as_str().ok_or_else(|| validation("missing balance body"))?;
    let candidate = callable_source::project_callable_source(
        package,
        package.function_signature(caller).map_err(validation)?,
        source,
    )?;
    // This local view is only for the production AST decoder. All pin and
    // obligation checks above use the original manifest with its dependencies.
    let mut manifest = package.manifest.clone();
    manifest.dependencies.clear();
    let mut view = Package::empty(manifest).as_unified_profile().map_err(validation)?;
    view.tables.insert("function_signatures".into(), package.tables["function_signatures"].clone());
    let row = json!({"function_signature_hash":signature,
        "canonical_body":{"encoding_version":AST_ENCODING_VERSION, "body":candidate}});
    if candidate.callable_form != ScalarCallableForm::Ordinary
        || unified_source::scalar_ir(&view, &row)? != *ir
    {
        return Err(validation("balance guard or direct call changed during projection"));
    }
    Ok((historical.body_hash().map_err(validation)?, candidate.body_hash().map_err(validation)?))
}

pub(super) fn compare(package: &Package) -> Result<BTreeMap<String, (String, String)>> {
    let (program, _) = Server::load_snapshot(Path::new(ROOT))?;
    if program.name != "0010-balance-transfer"
        || program.unified
        || package.is_unified_profile()
        || package.manifest != program.manifest
        || package.tables != program.tables
    {
        return Err(validation("expected the shipped balance-transfer snapshot"));
    }
    Ok(BTreeMap::from([(CALLER.into(), project(package)?)]))
}

#[test]
fn balance_projection_keeps_the_direct_call_and_its_context() -> Result<()> {
    let package = Server::load_snapshot(Path::new(ROOT))?.0.package();
    let pairs = compare(&package)?;
    assert_eq!(pairs[CALLER].0, pairs[CALLER].1);
    // Both changes keep the same callee and contract. The call edge alone
    // cannot distinguish the wrong branch or an exchange of two U64 slots.
    let caller = &package.tables["functions"][CALLER];
    let source = caller["canonical_body"].as_str().unwrap();
    for changed in [
        source.replace("amount == 0u64", "amount != 0u64"),
        source.replace("source, destination", "destination, source"),
    ] {
        let body = callable_source::project_callable_source(
            &package,
            package.function_signature(caller).map_err(validation)?,
            &changed,
        )?;
        assert_ne!(pairs[CALLER].0, body.body_hash().map_err(validation)?);
    }
    let (id, edge) = package.tables["verification_obligations"]
        .iter()
        .find(|(_, row)| row["kind"] == "call_compatibility" && row["caller_impl_hash"] == CALLER)
        .unwrap();
    let callee = edge["callee_impl_hash"].as_str().unwrap();
    let required = &edge["caller_required_contract_hash"];
    let mut changed = package.clone();
    let rows = changed.tables.get_mut("verification_obligations").unwrap();
    rows.get_mut(id).unwrap()["verification_context_hash"] = json!("00".repeat(32));
    assert!(project(&changed).is_err());
    changed.tables.get_mut("verification_obligations").unwrap().remove(id);
    assert!(project(&changed).is_err());
    let mut changed = package.clone();
    changed.tables.get_mut("contract_rules").unwrap().retain(|_, row| row["contract_hash"] != *required);
    assert!(project(&changed).is_err());
    let mut changed = package.clone();
    changed.tables.get_mut("functions").unwrap().get_mut(callee).unwrap()["os"] = json!("linux");
    assert!(project(&changed).is_err());
    Ok(())
}
