//! Resolve the exact local providers used by the checked Stage 2 validator.

mod memory;
mod numeric;
mod ordinary_call_inventory;
mod ordinary_rust;
pub(super) mod ordinary_output;
mod provider_native_correspondence;
mod ordinary_vir;
mod ordinary_vir_preflight;

pub(super) fn ordinary_covers(row: &serde_json::Value) -> bool {
    ordinary_vir::covers(row)
}

pub(super) fn ordinary_reference_ir(package: &Package, row: &Value) -> Result<serde_json::Value> {
    let selected = ordinary_vir::reopen(package, row)?;
    Ok(serde_json::json!(selected.providers.iter().map(|call| serde_json::json!({
        "callee_impl_hash": call.callee_impl_hash,
        "required_contract_hash": call.required_contract_hash,
    })).collect::<Vec<_>>()))
}

pub(super) use ordinary_vir_preflight::author as author_ordinary;
#[cfg(test)]
pub(super) use ordinary_vir_preflight::require_source_verification;
#[cfg(test)]
pub(crate) mod active_native_comparison;
#[cfg(test)]
pub(crate) mod binary_opcode_proof;
#[cfg(test)]
pub(crate) mod call_opcode_proof;
#[cfg(test)]
pub(crate) mod header_proof;
#[cfg(test)]
pub(crate) mod kind_proof;
#[cfg(test)]
pub(crate) mod mutable_opcode_proof;
#[cfg(test)]
pub(crate) mod ordinary_join_comparison;
#[cfg(test)]
pub(crate) mod signed_reader_comparison;
#[cfg(test)]
pub(crate) mod wide_allocation_proof;

use super::{
    changes, frame_layout, native, obligations::ResolvedCall, unified_source, validation, Package,
    Result,
};
use llmlang_spg::{
    canonical_ast::{
        DirectCall, ScalarCallableForm, ScalarCallableKind, ACTIVE_BOOTSTRAP_CAPACITY,
        ACTIVE_BOOTSTRAP_FRAME_LAYOUT, ACTIVE_BOOTSTRAP_SIGNED_READ, ACTIVE_BOOTSTRAP_STRIDE,
        BOOTSTRAP_LENGTH_CONTRACT,
    },
    semantic_identity::SemanticFunction,
    CallableKind, CALLABLE_EFFECTS_LANGUAGE_VERSION,
};
use serde_json::Value;

/// Resolve one portable direct provider and replay its named source against its identity.
fn provider<'a>(
    package: &'a Package,
    implementation: &str,
    contract: &str,
    expected_signature: &str,
) -> Result<(&'a Value, ResolvedCall)> {
    let row = package.tables["functions"]
        .get(implementation)
        .ok_or_else(|| {
            validation(format!(
                "missing exact frame validator provider {implementation}"
            ))
        })?;
    if !unified_source::is_unified_row(package, row) {
        return Err(validation(
            "frame validator requires active unified providers",
        ));
    }
    native::check_direct_target(row)?;
    // This validates both hashes and independently reprojects the stored named text.
    let function = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let replay = unified_source::decode_row(package, row)?;
    if function.provided_contract_hash != contract
        || function.named_text.is_none()
        || signature.typed.get("safety").is_some()
        || signature.callable_kind() != CallableKind::Synchronous
        || llmlang_spg::function_signature_text(&signature.typed).map_err(validation)?
            != expected_signature
        || replay.body.callable_form != ScalarCallableForm::Ordinary
        || replay.body.callable_kind != ScalarCallableKind::Synchronous
    {
        return Err(validation(format!(
            "frame validator provider {implementation} must retain its exact named checked body and signature",
        )));
    }
    Ok((
        row,
        ResolvedCall {
            callee_impl_hash: implementation.into(),
            required_contract_hash: contract.into(),
            binding: None,
        },
    ))
}

/// Validate the five ordered call sites and return the four unique resolved dependencies.
pub(super) fn resolve_providers(
    package: &Package,
    provided: &str,
    sites: &[DirectCall; 5],
) -> Result<[ResolvedCall; 4]> {
    if !package.is_unified_profile()
        || package.manifest.language_version != CALLABLE_EFFECTS_LANGUAGE_VERSION
    {
        return Err(validation(
            "frame validator requires the unified callable-effects profile",
        ));
    }
    let empty = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if provided != empty || empty != BOOTSTRAP_LENGTH_CONTRACT {
        return Err(validation(
            "frame validator requires its exact empty provided contract",
        ));
    }
    changes::check_exact_function_contract(package, &empty)?;

    if *sites != ordinary_call_inventory::expected_sites() {
        return Err(validation(
            "frame validator requires exact ordered provider pins and contracts",
        ));
    }

    let (_, capacity) = provider(
        package,
        ACTIVE_BOOTSTRAP_CAPACITY,
        &empty,
        "(length: I32, capacity: I32) -> I32",
    )?;
    let (layout_row, layout) = provider(
        package,
        ACTIVE_BOOTSTRAP_FRAME_LAYOUT,
        &empty,
        "(input: ByteSlice, count: I32) -> I32",
    )?;
    let (_, stride) = provider(
        package,
        ACTIVE_BOOTSTRAP_STRIDE,
        &empty,
        "(index: I32) -> I32",
    )?;
    let (_, read) = provider(
        package,
        ACTIVE_BOOTSTRAP_SIGNED_READ,
        &empty,
        "(input: ByteSlice, offset: I32) -> I32",
    )?;
    let layout_dependencies = frame_layout::checked_row(package, layout_row)?
        .ok_or_else(|| validation("frame validator requires the exact checked layout body"))?;
    if layout_dependencies != [stride.clone(), read.clone()] {
        return Err(validation(
            "frame validator layout must use the same stride and signed reader",
        ));
    }
    Ok([capacity, layout, stride, read])
}

/// Check the typed provider bodies selected by preflight and connect the layout premise scopes.
fn checked_provider_facts(package: &Package, providers: &[ResolvedCall; 4]) -> Result<Value> {
    use llmlang_spg::canonical_ast::frame_validator::{
        layout_facts::checked_layout,
        reader_facts::checked_reader,
        scalar_facts::{checked_capacity, checked_stride},
    };
    let body = |provider: &ResolvedCall| {
        let row = &package.tables["functions"][&provider.callee_impl_hash];
        Ok::<_, super::ServerError>(unified_source::decode_row(package, row)?.body)
    };
    let [capacity, layout, stride, read] = providers;
    let capacity = checked_capacity(&body(capacity)?).map_err(validation)?;
    let layout = checked_layout(&body(layout)?).map_err(validation)?;
    let stride = checked_stride(&body(stride)?).map_err(validation)?;
    let read = checked_reader(&body(read)?).map_err(validation)?;
    layout
        .check_leaf_ranges(&stride, &read)
        .map_err(validation)?;
    Ok(serde_json::json!({
        "scope": "CANONICAL_AST",
        "capacity": capacity,
        "layout": layout,
        "stride": stride,
        "read": read,
        "layout_premises_supported": true,
    }))
}
/// Replay the exact portable candidate and report its verification inputs without staging it.
pub(super) fn require_whole_body_verification(
    package: &Package,
    signature: &llmlang_spg::FunctionSignature,
    source: &str,
    provided: &str,
    (arch, os): (&str, &str),
) -> Result<String> {
    use llmlang_spg::canonical_ast::frame_validator::{checked_calls, BODY_HASH, SIGNATURE};
    use serde_json::json;

    if (arch, os) != ("", "") {
        return Err(super::invalid(
            "the frame validator requires portable scope",
        ));
    }
    let syntax = syn::parse_str(source).map_err(super::validation)?;
    let body =
        super::callable_source::project_named_byte_body(package, signature.clone(), &syntax)?;
    let calls = checked_calls(&body).map_err(super::validation)?;
    use llmlang_spg::named_function_text::NamedFunctionText;
    let canonical_source =
        NamedFunctionText::render_frame_validator_candidate(&syntax).map_err(validation)?;
    let rendered = syn::parse_str(&canonical_source).map_err(validation)?;
    let replay = super::callable_source::project_named_byte_body(package, signature.clone(), &rendered)?;
    if NamedFunctionText::render_frame_validator_candidate(&rendered).map_err(validation)?
        != canonical_source
        || replay != body
    {
        return Err(validation("named frame validator text changes its exact typed body"));
    }
    let providers = resolve_providers(package, provided, &calls)?;
    let provider_facts = checked_provider_facts(package, &providers)?;
    let (accesses, paths) =
        llmlang_spg::canonical_ast::frame_validator::path_facts::checked_memory_paths(&body)
            .map_err(super::validation)?;
    let sites = llmlang_spg::canonical_ast::frame_validator::numeric::checked_numeric_sites(&body)
        .map_err(super::validation)?;
    let mut numeric_bounds = numeric::check(&sites)?;
    numeric_bounds["body_hash"] = json!(BODY_HASH);
    numeric_bounds["scope"] = json!("CANONICAL_AST");
    numeric_bounds["sites"] = serde_json::to_value(&sites)?;
    numeric_bounds["range_sources"] = json!({
        "guarded_length": { "guard": paths.length_guard },
        "frame_length": { "guard": paths.capacity_rejection, "call_sites": ["capacity_minimum", "capacity_maximum"] },
        "count": { "guard": paths.capacity_rejection, "call_sites": ["capacity_minimum", "capacity_maximum"] },
        "record": { "guard": paths.record_loop, "call_sites": ["layout"] },
        "offset": { "guard": paths.stride_match, "call_sites": ["stride"] },
        "signed_stride": { "guard": paths.stride_match, "call_sites": ["stride"] },
        "signed_opcode": { "guard": paths.negative_reader_rejection, "call_sites": ["read"] },
        "clear_cursor": { "guard": paths.clearing_loop },
        "frame_byte": { "type": "u8" },
        "reader_byte": { "type": "u8", "guard": paths.negative_reader_rejection, "call_sites": ["read"] },
    });
    let state = llmlang_spg::canonical_ast::frame_validator::state::checked_state(&body)
        .map_err(super::validation)?;
    let dispatch = llmlang_spg::canonical_ast::frame_validator::dispatch::checked_dispatch(&body)
        .map_err(validation)?;
    let mut memory_bounds = memory::check(&accesses)?;
    memory_bounds["body_hash"] = json!(BODY_HASH);
    memory_bounds["accesses"] = serde_json::to_value(&accesses)?;
    let mut paths = serde_json::to_value(paths)?;
    paths["body_hash"] = json!(BODY_HASH);
    paths["status"] = json!("CHECKED_DIRECT_ACCESS_GUARDS");
    memory_bounds["path_facts"] = paths;
    memory_bounds["premise_sources"] = json!({
        "capacity_success": { "call_sites": ["capacity_minimum", "capacity_maximum"], "requires_provider_conformance": true },
        "layout_success": { "call_sites": ["layout"], "requires_provider_conformance": true },
        "checked_stride_success": { "call_sites": ["stride"], "requires_provider_conformance": true },
        "record_loop": { "body_hash": BODY_HASH, "requires_path_proof": true },
        "clear_loop": { "body_hash": BODY_HASH, "requires_path_proof": true },
        "unsigned_byte": { "type": "u8", "minimum": 0, "maximum": 255 },
    });
    let call_sites = [
        "capacity_minimum",
        "capacity_maximum",
        "layout",
        "stride",
        "read",
    ]
    .into_iter()
    .zip(calls)
    .map(|(role, call)| {
        json!({
            "role": role,
            "implementation_hash": call.impl_hash,
            "required_contract_hash": call.required_contract_hash,
        })
    })
    .collect::<Vec<_>>();
    let providers = providers
        .into_iter()
        .map(|provider| {
            let row = &package.tables["functions"][&provider.callee_impl_hash];
            json!({
                "implementation_hash": provider.callee_impl_hash,
                "body_hash": row["body_hash"],
                "function_signature_hash": row["function_signature_hash"],
                "provided_contract_hash": row["provided_contract_hash"],
            })
        })
        .collect::<Vec<_>>();
    Err(super::invalid("frame validator whole-body verification is required").with_verification(json!({
        "frame_validator": {
            "status": "REQUIRES_WHOLE_BODY_VERIFICATION",
            "body_hash": BODY_HASH,
            "signature": SIGNATURE,
            "canonical_source": canonical_source,
            "provided_contract_hash": provided,
            "target": { "arch": arch, "os": os },
            "language_version": package.manifest.language_version,
            "language_component_registry_digest": package.manifest.language_component_registry_digest,
            "call_sites": call_sites,
            "providers": providers,
            "provider_facts": provider_facts,
            "memory_bounds": memory_bounds,
            "numeric_bounds": numeric_bounds,
            "state_facts": state,
            "dispatch_facts": dispatch,
        }
    })))
}
