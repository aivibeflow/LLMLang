//! Standalone Unit completion for the whole-block stores of ADR-049.
use super::{changes, native, unified_source, validation, Package, Result};
use llmlang_spg::canonical_ast::{
    self as canonical, AuthoredExpression, AuthoredStatement, BodyType, ScalarBody,
};
use llmlang_spg::SimdType;
use quote::{quote, ToTokens};
use serde_json::Value;

fn signature(version: &str, typed: &Value) -> Result<([syn::Ident; 2], BodyType)> {
    let invalid =
        || validation("Unit store requires the matching exclusive WriteBlock and Vector prototype");
    let Some([destination, value]) = typed["parameters"].as_array().map(Vec::as_slice) else {
        return Err(invalid());
    };
    let kind = |p: &Value| {
        p["type"]
            .as_str()
            .and_then(|ty| llmlang_spg::simd_type(version, ty))
    };
    let (
        Some((SimdType::WriteBlock, lane, count)),
        Some((SimdType::Vector, vector_lane, vector_count)),
    ) = (kind(destination), kind(value))
    else {
        return Err(invalid());
    };
    if typed["result"] != "Unit"
        || lane != vector_lane
        || count != vector_count
        || typed.get("safety").is_some()
        || typed.get("callable_kind").is_some()
        || typed.get("type_parameters").is_some()
    {
        return Err(invalid());
    }
    let name = |p: &Value| -> Result<syn::Ident> {
        syn::parse_str(p["name"].as_str().ok_or_else(invalid)?).map_err(validation)
    };
    let names = [name(destination)?, name(value)?];
    let vector = canonical::parse_body_type_annotation(value["type"].as_str().ok_or_else(invalid)?)
        .map_err(validation)?;
    Ok((names, vector))
}

pub(super) fn project(package: &Package, typed: &Value, source: &str) -> Result<ScalarBody> {
    let ([destination, value], vector) = signature(&package.manifest.language_version, typed)?;
    let syntax: syn::Block = syn::parse_str(source).map_err(validation)?;
    if destination == "vector_to_array"
        || value == "vector_to_array"
        || syntax.to_token_stream().to_string()
            != quote!({ *#destination = vector_to_array(#value); }).to_string()
    {
        return Err(validation(
            "expected one whole-block store into the exclusive parameter",
        ));
    }
    let BodyType::Vector { element, length } = &vector else {
        return Err(validation("expected a matching vector for the store"));
    };
    let array = BodyType::Array {
        element: element.clone(),
        length: *length,
    };
    let destination = destination.to_string();
    let value = value.to_string();
    let store = AuthoredExpression::SimdStore {
        ty: vector.clone(),
        destination: Box::new(AuthoredExpression::Name(destination.clone())),
        value: Box::new(AuthoredExpression::Name(value.clone())),
    };
    ScalarBody::normalize(
        &[(destination, array), (value, vector)],
        BodyType::Unit,
        &[AuthoredStatement::Discard(store)],
    )
    .map_err(validation)
}

pub(super) fn check(
    package: &Package,
    typed: &Value,
    body: &ScalarBody,
    provided: &str,
    scope: native::Target<'_>,
) -> Result<[syn::Ident; 2]> {
    let (names, vector) = signature(&package.manifest.language_version, typed)?;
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
    if provided != empty {
        return Err(validation(
            "standalone SIMD stores require the exact empty provided contract",
        ));
    }
    changes::check_exact_function_contract(package, provided)?;
    Ok(names)
}

pub(super) fn checked_row(package: &Package, row: &Value) -> Result<Option<[syn::Ident; 2]>> {
    if !unified_source::is_unified_row(package, row) {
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
