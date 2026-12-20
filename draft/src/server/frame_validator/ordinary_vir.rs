//! Bind the whole-body validator VIR to the exact ordinary verification subject.

use super::{ordinary_call_inventory, ordinary_vir_preflight, resolve_providers};
use crate::{hash, unified_source, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{frame_validator::ORDINARY_BODY_HASH, verification_ir},
    named_function_text::ordinary_validator::TARGET,
    semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) const PROOF_GAP: &str =
    "the frame validator requires whole-body state and provider verification conditions";

/// Project an exact ordinary validator row before it reaches the scalar verifier.
/// The derived obligation inputs still require symbolic state and checked evidence.
pub(in crate) fn require_checked(package: &Package, row: &Value) -> Result<()> {
    if row["body_hash"] != ORDINARY_BODY_HASH {
        return Ok(());
    }
    let implementation = row["impl_hash"].as_str()
        .ok_or_else(|| validation("missing ordinary validator implementation identity"))?;
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    if function.named_text.is_none() {
        return Err(validation("ordinary validator verification requires the named body"));
    }
    let target = llmlang_spg::target_scope(row).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let body = unified_source::decode_row(package, row)?;
    let vir = verification_ir::frame_validator::project(&body, &signature, target)
        .map_err(validation)?;
    let sites = ordinary_call_inventory::reopened_calls(&row["canonical_body"])?;
    let providers = resolve_providers(
        package,
        row["provided_contract_hash"].as_str().ok_or_else(|| validation("missing validator contract"))?,
        &sites,
    )?;
    let expected = sites.iter().zip(ordinary_call_inventory::CALL_PATHS);
    if target != TARGET || !vir.calls().eq(expected) {
        return Err(validation("ordinary validator VIR changed the selected call sites or target"));
    }
    let provider_rows = ordinary_vir_preflight::provider_diagnostics(package, &providers);
    let identity = hash(&(
        "llmlang-ordinary-frame-verification-ir/v1",
        target,
        &package.manifest.language_version,
        &package.manifest.language_component_registry_digest,
        &row["impl_hash"],
        &row["body_hash"],
        &row["function_signature_hash"],
        &row["provided_contract_hash"],
        provider_rows,
        &vir,
    ))?;
    let mut counts = BTreeMap::new();
    for kind in vir.obligation_kinds() {
        *counts.entry(kind).or_insert(0) += 1;
    }
    let vir = serde_json::to_value(&vir)?;
    Err(validation(PROOF_GAP).with_verification(json!({
        "projection": {
            "status": "PROJECTED",
            "schema_version": vir["schema_version"],
            "digest": identity,
            "entry": vir["entry"][0],
            "entry_narrowing": vir["entry_narrowing"],
            "loops": [&vir["state"]["record"], &vir["state"]["clearing"]],
            "dispatch": vir["dispatch"],
            "bounded_state": vir["bounded_state"],
            "obligation_sites": counts,
        },
    })))
}
