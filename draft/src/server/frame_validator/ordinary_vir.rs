//! Bind the whole-body validator VIR to the exact ordinary verification subject.

use super::{ordinary_call_inventory, ordinary_rust, ordinary_vir_preflight, resolve_providers};
use crate::{
    callable_source::validator_native_comparison::ordinary_candidate, hash, native, unified_source,
    validation, Package, Result,
};
use llmlang_spg::{
    canonical_ast::{frame_validator::{dispatch, ORDINARY_BODY_HASH}, verification_ir},
    named_function_text::ordinary_validator::{encode_candidate, CandidateScope, OWNER, TARGET},
    semantic_identity::SemanticFunction,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub(super) const PROOF_GAP: &str =
    "the frame validator requires checked ordinary package linkage and named publication evidence";

/// Check the exact ordinary validator source before the scalar verifier.
/// The checked candidate item is scoped to its body and remains outside package admission.
pub(in crate) fn require_checked(package: &Package, row: &Value) -> Result<()> {
    if row["body_hash"] != ORDINARY_BODY_HASH {
        return Ok(());
    }
    let implementation = row["impl_hash"].as_str()
        .ok_or_else(|| validation("missing ordinary validator implementation identity"))?;
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let named = function.named_text.as_ref()
        .ok_or_else(|| validation("ordinary validator verification requires the named body"))?;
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
    let (replayed, _) = encode_candidate(
        CandidateScope { owner: OWNER, manifest: &package.manifest, target },
        &function.function_signature_hash,
        &named.text,
        |reference| ordinary_vir_preflight::resolve(package, &providers, reference),
    ).map_err(validation)?;
    if replayed.impl_hash != function.impl_hash
        || replayed.canonical_body != function.canonical_body
        || replayed.named_text.as_ref() != Some(named)
    {
        return Err(validation("validator named replay differs from its exact verification subject"));
    }
    let provider_rows = ordinary_vir_preflight::provider_diagnostics(package, &providers);
    let provider_bodies = providers.iter().map(|provider| {
        let row = &package.tables["functions"][&provider.callee_impl_hash];
        Ok(unified_source::decode_row(package, row)?.body)
    }).collect::<Result<Vec<_>>>()?;
    let [capacity, layout, stride, reader] = provider_bodies.as_slice() else {
        return Err(validation("ordinary validator proof requires the four checked providers"));
    };
    let correspondence = vir.check_correspondence(&body.body).map_err(validation)?;
    let source = vir.check_source([capacity, layout, stride, reader]).map_err(validation)?;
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
    let source_identity = hash(&("llmlang-validator-source-vcs/v2", &identity, &source))?;
    let correspondence_identity = hash(&(
        "llmlang-validator-ordered-correspondence/v1", &identity, &named.text,
        &source_identity, &correspondence,
    ))?;
    let transitions = dispatch::transition::check(&body.body).map_err(validation)?;
    let transition_laws = hash(&dispatch::transition::LAW_SOURCE)?;
    let transition_identity = hash(&(
        "llmlang-validator-dispatch-transition/v1", &correspondence_identity, &transition_laws, &transitions,
    ))?;
    let entry_composition = vir.check_entry_composition(&body.body, &source, &transitions)
        .map_err(validation)?;
    let entry_laws = hash(&verification_ir::frame_validator::entry_composition::LAW_SOURCE)?;
    let entry_identity = hash(&(
        "llmlang-validator-entry-composition/v1", &transition_identity, &entry_laws, &entry_composition,
    ))?;
    let symbol = native::source_symbol(implementation);
    let symbols = providers
        .each_ref()
        .map(|provider| native::source_symbol(&provider.callee_impl_hash));
    let candidate = ordinary_candidate(&body.body, &symbol, &symbols)?;
    let rust = ordinary_rust::check(&body.body, &symbol, &candidate)?;
    let rust_identity = hash(&(
        "llmlang-validator-rust-candidate-correspondence/v1",
        &entry_identity,
        &rust,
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
            "correspondence": {
                "status": "CHECKED_ORDERED_CORRESPONDENCE",
                "digest": correspondence_identity,
                "checked": correspondence,
                "entry_and_record_geometry": "CHECKED",
            },
            "dispatch_transition": {
                "status": "CHECKED_CONDITIONAL_TRANSITIONS",
                "digest": transition_identity,
                "law_source_digest": transition_laws,
                "checked": transitions,
            },
            "entry_composition": {
                "status": "CHECKED_ENTRY_COMPOSITION",
                "digest": entry_identity,
                "law_source_digest": entry_laws,
                "checked": entry_composition,
            },
            "rust_emission": {
                "status": "CHECKED_CANDIDATE_ITEM",
                "digest": rust_identity,
                "item_digest": rust.item_digest,
                "checked": rust.checked,
            },
            "source_verification": {
                "status": "CHECKED_SOURCE",
                "digest": source_identity,
                "deductions": source,
                "remaining": "checked ordinary package linkage and named-record admission",
            },
        },
    })))
}
