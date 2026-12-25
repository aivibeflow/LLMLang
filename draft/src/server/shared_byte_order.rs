//! Admit only the shipped read-only comparator and its 64-byte table search.
use super::{changes, native, obligations::ResolvedCall, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{DirectCall, byte_program::refusal},
    named_function_text::NamedFunctionText,
};
use serde_json::Value;

pub(super) fn covers(signature: &Value) -> bool {
    matches!(signature["result"].as_str(), Some("I32" | "Bool"))
        && signature["parameters"].as_array().is_some_and(|parameters| {
            matches!(parameters.as_slice(), [left, right]
                if left["type"] == "ByteSlice" && right["type"] == "ByteSlice")
        })
}

pub(super) fn resolve(
    package: &Package, provided: &str, reference: Option<DirectCall>,
) -> Result<Option<ResolvedCall>> {
    let empty = changes::contract_identity(
        &package.manifest, "function", &Value::Null, std::iter::empty(),
    )?;
    let rule = if reference.is_some() { "reject_unless(n0 >= 64)" } else { "ordering_trit(result)" };
    if provided != empty && refusal::scalar_rule(provided) != Some(rule)
        && !(reference.is_some() && refusal::scalar_rule(provided) == Some("signature_search()")) {
        return Err(validation("shared-byte comparison and search require a supported contract"));
    }
    let Some(reference) = reference else { return Ok(None); };
    if !refusal::comparator(&reference) {
        return Err(validation("shared table search requires the active exact comparator and its exact contract"));
    }
    let row = package.tables["functions"].get(&reference.impl_hash)
        .ok_or_else(|| validation("missing active shared-byte comparator"))?;
    native::check_direct_target(row)?;
    let signature = package.function_signature(row).map_err(validation)?;
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    let (body, nested) = text.shared_order(&signature).map_err(validation)?;
    if nested.is_some() || row["provided_contract_hash"] != reference.required_contract_hash
        || super::unified_source::decode_row(package, row)? != body
    {
        return Err(validation("shared table search needs its exact named comparator body"));
    }
    Ok(Some(ResolvedCall {
        callee_impl_hash: reference.impl_hash,
        required_contract_hash: reference.required_contract_hash,
        binding: None,
    }))
}

// The outer option identifies this family. Only the search has a direct call.
pub(super) fn checked_row(package: &Package, row: &Value) -> Result<Option<Option<ResolvedCall>>> {
    if row["named_text"].is_null()
        || row["canonical_body"]["body"]["kind"] == llmlang_spg::canonical_ast::byte_program::KIND
    {
        return Ok(None);
    }
    let signature = package.function_signature(row).map_err(validation)?;
    if !covers(&signature.typed) {
        return Ok(None);
    }
    let text: NamedFunctionText = serde_json::from_value(row["named_text"].clone()).map_err(validation)?;
    let (body, reference) = text.shared_order(&signature).map_err(validation)?;
    if super::unified_source::decode_row(package, row)? != body {
        return Err(validation("shared-byte comparison text changes its canonical body"));
    }
    let provided = row["provided_contract_hash"].as_str()
        .ok_or_else(|| validation("missing shared-byte comparison contract"))?;
    resolve(package, provided, reference).map(Some)
}

pub(super) fn lower(signature: &Value, call: Option<&ResolvedCall>) -> Result<syn::Block> {
    let parameter = |index: usize| {
        syn::parse_str::<syn::Ident>(signature["parameters"][index]["name"].as_str()
            .ok_or_else(|| validation("missing shared-byte comparison parameter"))?).map_err(validation)
    };
    let (left, right) = (parameter(0)?, parameter(1)?);
    if let Some(call) = call {
        let order = native::source_symbol(&call.callee_impl_hash);
        // high never exceeds the count of complete records. With low < high,
        // middle < high, so both endpoints fit and both updates shrink the interval.
        return Ok(syn::parse_quote!({
            let (__signatures, __key) = (#left, #right);
            let mut __low = 0;
            let mut __high = __signatures.len() / 64;
            while __low < __high {
                let __middle = __low + (__high - __low) / 2;
                let __start = __middle * 64;
                let __order = #order(&__signatures[__start..__start + 64], __key)?;
                if __order < 0 { __low = __middle + 1; }
                else if __order > 0 { __high = __middle; }
                else { return Ok(true); }
            }
            Ok(false)
        }));
    }
    // The minimum bounds each byte read. After the shared prefix the
    // original signed comparison of the two lengths supplies the result.
    Ok(syn::parse_quote!({
        let (__left, __right) = (#left, #right);
        let __a_length = __left.len();
        let __b_length = __right.len();
        let __length = if __a_length < __b_length { __a_length } else { __b_length };
        let mut __at = 0;
        while __at < __length {
            if __left[__at] < __right[__at] { return Ok(-1); }
            if __left[__at] > __right[__at] { return Ok(1); }
            __at += 1;
        }
        Ok(if __a_length < __b_length { -1 } else if __a_length > __b_length { 1 } else { 0 })
    }))
}
