//! Derive and replay the canonical named File.seek row and its exact caller edge.

use super::{
    derive, file_seek_active, pin, validation, NativeFileSeek, Program, Result, SemanticFunction,
    Server, Value,
};
use llmlang_spg::named_function_text::NamedFunctionText;

/// Derive the native inputs before the caller obligation is generated.
pub(super) fn derive_row(
    server: &Server,
    owner: &Program,
    implementation: &str,
    row: &Value,
) -> Result<NativeFileSeek> {
    let mut package = owner.package();
    if !package.is_unified_profile() || package.tables["functions"].get(implementation) != Some(row)
    {
        return Err(validation("missing exact staged File seek function row"));
    }
    let candidate = SemanticFunction::from_row(implementation, row).map_err(validation)?;
    let operation =
        file_seek_active::FileSeek::from_body(&candidate.canonical_body).map_err(validation)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let signature_hash = package
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    if signature_hash != candidate.function_signature_hash {
        return Err(validation("staged File seek signature is not canonical"));
    }
    let named = candidate
        .named_text
        .as_ref()
        .ok_or_else(|| validation("staged File seek requires retained named text"))?;
    let (canonical_text, canonical_body) =
        NamedFunctionText::from_file_seek(&named.text, &signature, operation.lseek)
            .map_err(validation)?;
    let expected = SemanticFunction::from_projection(
        &signature_hash,
        canonical_body,
        &candidate.provided_contract_hash,
        &candidate.arch,
        &candidate.os,
        Some(canonical_text),
    )
    .map_err(validation)?;
    if expected.to_row().map_err(validation)? != *row {
        return Err(validation("staged File seek function row is not canonical"));
    }

    derive(server, owner, &expected, &signature, &named.text)
}

/// Re-derive the caller and verify its exact keyed obligation in the same graph.
pub(super) fn replay_staged(
    server: &Server,
    owner: &Program,
    implementation: &str,
    row: &Value,
) -> Result<NativeFileSeek> {
    let plan = derive_row(server, owner, implementation, row)?;
    let obligation = &plan.evidence["candidate_call_compatibility"];
    let key = pin(&obligation["obligation_hash"])?;
    let obligations = &owner.tables["verification_obligations"];
    let mut caller_rows = obligations
        .iter()
        .filter(|(_, entry)| {
            entry["kind"] == "call_compatibility" && entry["caller_impl_hash"] == implementation
        })
        .map(|(stored_key, entry)| (stored_key.as_str(), entry));
    if caller_rows.next() != Some((key, obligation)) || caller_rows.next().is_some() {
        return Err(validation(
            "staged File seek differs from its exact keyed caller obligation",
        ));
    }
    Ok(plan)
}
