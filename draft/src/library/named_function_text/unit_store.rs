//! Canonical text for the closed whole-block Unit store of ADR-049.
use crate::canonical_ast::{self as canonical, AuthoredExpression, AuthoredStatement, BodyType, ScalarBody};
use crate::{invalid, Result, SimdType};
use proc_macro2::TokenStream;
use serde_json::Value;

/// Resolve the matching exclusive destination and vector operand.
pub fn parameters(version: &str, typed: &Value) -> Result<([syn::Ident; 2], BodyType)> {
    let invalid_shape =
        || invalid("Unit store requires the matching exclusive WriteBlock and Vector prototype");
    let Some([destination, value]) = typed["parameters"].as_array().map(Vec::as_slice) else {
        return Err(invalid_shape());
    };
    let kind = |p: &Value| {
        p["type"]
            .as_str()
            .and_then(|ty| crate::simd_type(version, ty))
    };
    let (
        Some((SimdType::WriteBlock, lane, count)),
        Some((SimdType::Vector, vector_lane, vector_count)),
    ) = (kind(destination), kind(value))
    else {
        return Err(invalid_shape());
    };
    if typed["result"] != "Unit"
        || lane != vector_lane
        || count != vector_count
        || typed.get("safety").is_some()
        || typed.get("callable_kind").is_some()
        || typed.get("type_parameters").is_some()
    {
        return Err(invalid_shape());
    }
    let name = |p: &Value| -> Result<syn::Ident> {
        syn::parse_str(p["name"].as_str().ok_or_else(invalid_shape)?).map_err(|error| invalid(error.to_string()))
    };
    let names = [name(destination)?, name(value)?];
    let vector = canonical::parse_body_type_annotation(value["type"].as_str().ok_or_else(invalid_shape)?)?;
    Ok((names, vector))
}

/// Validate and format the one store admitted by the whole-block prototype.
pub(super) fn project(version: &str, typed: &Value, source: &str) -> Result<(String, ScalarBody)> {
    let ([destination, value], vector) = parameters(version, typed)?;
    let text = format!("{{\n    *{destination} = vector_to_array({value});\n}}");
    let syntax: TokenStream = source.parse().map_err(|error: proc_macro2::LexError| invalid(error.to_string()))?;
    let expected: TokenStream = text.parse().map_err(|error: proc_macro2::LexError| invalid(error.to_string()))?;
    if destination == "vector_to_array"
        || value == "vector_to_array"
        || syntax.to_string() != expected.to_string()
    {
        return Err(invalid(
            "expected one whole-block store into the exclusive parameter",
        ));
    }
    let BodyType::Vector { element, length } = &vector else {
        return Err(invalid("expected a matching vector for the store"));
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
    let body = ScalarBody::normalize(
        &[(destination, array), (value, vector)],
        BodyType::Unit,
        &[AuthoredStatement::Discard(store)],
    )?;
    Ok((text, body))
}

/// Recognize a stored whole-block store prototype before scalar replay.
pub(super) fn is_signature(prototype: &str) -> bool {
    prototype.ends_with(") -> Unit") && prototype.contains("WriteBlock<")
}

/// Reconstruct the store and require byte-stable canonical text.
pub(super) fn replay(prototype: &str, source: &str) -> Result<ScalarBody> {
    let manifest = crate::Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    let signature = crate::parse_function_signature(&manifest, prototype)?;
    let (rendered, body) = project(&manifest.language_version, &signature.typed, source)?;
    if rendered != source {
        return Err(invalid("noncanonical named SIMD store text"));
    }
    Ok(body)
}
