//! Instantiate the ordinary scalar proof request for each supported ABI.
//! Persist named inputs with the request and rederive them before solver use.
use super::{hash, native, validation, Package, Result};
use llmlang_spg::{
    structure_layout::TargetAbiProfile,
    target_word::{uses_words, WordReceipt},
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

type Subjects = BTreeMap<String, WordReceipt>;

/// Portable rows must discharge both instances. A narrower scope only
/// requires the matching ABI, even in a package containing portable rows.
fn profile_for(row: &Value, target: native::Target<'_>) -> Result<TargetAbiProfile> {
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    let selected = [target, native::LINUX_I686, native::LINUX_X86_64]
        .into_iter()
        .find(|&candidate| llmlang_spg::target_matches(scope, candidate))
        .ok_or_else(|| validation("function scope has no supported word ABI"))?;
    TargetAbiProfile::for_word_target(selected).map_err(validation)
}

pub(super) fn inputs(package: &Package, request: &Value) -> Result<Vec<Subjects>> {
    let functions = request["package"]["tables"]["functions"]
        .as_object()
        .ok_or_else(|| validation("missing proof function table"))?;
    let mut inputs = Vec::new();
    for target in [native::LINUX_I686, native::LINUX_X86_64] {
        let mut subjects = Subjects::new();
        for id in functions.keys() {
            let Some(row) = package.tables["functions"].get(id) else {
                continue;
            };
            let ast = &row["canonical_body"];
            if !uses_words(ast) {
                continue;
            }
            let abi = profile_for(row, target)?;
            subjects.insert(
                id.clone(),
                WordReceipt::derive(id, ast, &abi).map_err(validation)?,
            );
        }
        if !subjects.is_empty() && !inputs.contains(&subjects) {
            inputs.push(subjects);
        }
    }
    Ok(inputs)
}

fn instantiate(package: &Package, request: &Value, index: usize) -> Result<Value> {
    let target = [native::LINUX_I686, native::LINUX_X86_64][index];
    let retained: Subjects = serde_json::from_value(request["word_inputs"][index].clone())?;
    let mut instance = request.clone();
    for (id, receipt) in &retained {
        let row = package.tables["functions"]
            .get(id)
            .ok_or_else(|| validation("missing word subject"))?;
        let profile = profile_for(row, target)?;
        receipt
            .replay(id, &row["canonical_body"], &profile)
            .map_err(validation)?;
        let view = &mut instance["package"]["tables"]["functions"][id];
        if view["canonical_body"] != super::unified_source::scalar_ir(package, row)?
            || view["typed_signature"]
                != super::scalar_source::proof_signature(package, row)
                    .map_err(validation)?
                    .typed
        {
            return Err(validation("stale word proof subject"));
        }
        receipt
            .specialize_signature(&mut view["typed_signature"])
            .map_err(validation)?;
        receipt
            .specialize_ir(&mut view["canonical_body"])
            .map_err(validation)?;
        view["word_receipt"] = json!(receipt);
    }
    if let Some(directory) = instance["proof_cache"]["directory"].as_str() {
        instance["proof_cache"]["directory"] =
            json!(std::path::Path::new(directory).join(hash(&json!(retained))?));
    }
    Ok(instance)
}

/// Preserve the normal scalar checks for each distinct set of target inputs.
/// Refuse a missing, extra or stale input before entering the solver cache.
pub(super) fn check(
    package: &Package,
    request: &Value,
    run: impl Fn(&Value) -> Result<Value>,
) -> Result<Value> {
    let expected = inputs(package, request)?;
    if expected.is_empty() || request["word_inputs"] != json!(expected) {
        return Err(validation("stale word proof inputs"));
    }
    let mut reports = Vec::new();
    for index in 0..expected.len() {
        let mut reply = run(&instantiate(package, request, index)?)?;
        if request["action"] == "verify" && reply["report"].is_object() {
            reports.push(json!({
                "inputs": expected[index],
                "checks": reply["report"]["checks"],
                "status": reply["report"]["status"],
                "boogie_source_sha256": reply["report"]["boogie_source_sha256"],
            }));
            reply["report"]["word_checks"] = json!(reports);
        }
        if reply["ok"] != true || index + 1 == expected.len() {
            return Ok(reply);
        }
    }
    Err(validation("missing word proof instance"))
}
