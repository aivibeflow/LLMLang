//! Admission for standalone Unit completion of the whole-block stores of ADR-049.
use super::{changes, native, unified_source, validation, Package, Result};
use llmlang_spg::{canonical_ast::ScalarBody, named_function_text::unit_simd_store_parameters};
use serde_json::Value;

pub(super) fn check(
    package: &Package,
    typed: &Value,
    body: &ScalarBody,
    provided: &str,
    scope: native::Target<'_>,
) -> Result<[syn::Ident; 2]> {
    let (names, vector) = unit_simd_store_parameters(&package.manifest.language_version, typed)
        .map_err(validation)?;
    if scope != native::LINUX_X86_64 {
        return Err(validation(
            "standalone SIMD stores require the Linux x86-64 scope",
        ));
    }
    if body.unit_simd_store().is_none() || body.parameters[1] != vector {
        return Err(validation(
            "SIMD store body must match the exact exclusive prototype",
        ));
    }
    let empty = changes::contract_identity(
        &package.manifest,
        "function",
        &Value::Null,
        std::iter::empty(),
    )?;
    if provided != empty
        && !super::unified_simd::lanes::matches_contract(package, typed, body, provided)?
    {
        return Err(validation(
            "standalone SIMD stores require the exact empty provided contract or matching store lane contract",
        ));
    }
    changes::check_exact_function_contract(package, provided)?;
    Ok(names)
}

pub(super) fn checked_row(package: &Package, row: &Value) -> Result<Option<[syn::Ident; 2]>> {
    if !unified_source::is_unified_row(package, row)
        || super::record_call::covers(row)
        || row["canonical_body"]["body"]["kind"] == llmlang_spg::named_function_text::record_mutation::KIND
    {
        return Ok(None);
    }
    let typed = package.function_signature(row).map_err(validation)?.typed;
    if row["canonical_body"]["body"]["result"] != "Unit" && typed["result"] != "Unit" {
        return Ok(None);
    }
    let provided = row["provided_contract_hash"]
        .as_str()
        .ok_or_else(|| validation("missing Unit store provided contract"))?;
    let scope = llmlang_spg::target_scope(row).map_err(validation)?;
    check(
        package,
        &typed,
        &unified_source::decode_row(package, row)?.body,
        provided,
        scope,
    )
    .map(Some)
}
