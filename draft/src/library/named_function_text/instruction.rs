//! Typed forwarding through an authorized instruction import. The caller retains
//! the interface requirement. The selected version is a graph input.
use super::{NamedFunctionText, TEXT_VERSION};
use crate::{canonical_ast::*, invalid, Result};

/// Recognize only a direct call through the configured instruction owner.
/// The exact retained import and proposal are checked independently.
pub fn recognizes(text: &str) -> bool {
    let Some((path, _)) = text
        .trim_start()
        .strip_prefix('{')
        .and_then(|s| s.trim_start().split_once('('))
    else {
        return false;
    };
    crate::primitive::operation_path(path).is_some_and(|op| {
        op.starts_with("simd_") || matches!(op, "sqrt_f16" | "from_f32_f16" | "to_f32_f16")
    })
}

pub(crate) fn shape(reference: &PackageCall, prototype: &str) -> Result<(Vec<BodyType>, BodyType)> {
    reference.validate()?;
    let manifest = crate::Manifest {
        language_version: crate::CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    };
    crate::resolve_function_signature(&manifest, &reference.function_signature_hash, prototype)?;
    let name = reference.qualified_interface.as_str();
    let (owner, operation) = crate::unified_imports::interface_parts(name)?;
    if !crate::primitive::authorized_owner(&reference.package_slot)
        || owner.replace("::", ".") != reference.package_slot
        || reference.required_interface_hash
            != crate::semantic_identity::interface_hash(
                name,
                &reference.required_contract_hash,
                &reference.function_signature_hash,
            )?
    {
        return Err(invalid("invalid instruction provider requirement"));
    }
    let (args, result) = prototype
        .strip_prefix('(')
        .and_then(|p| p.split_once(") -> "))
        .ok_or_else(|| invalid("invalid instruction signature"))?;
    let types = args
        .split(", ")
        .map(|a| {
            a.split_once(": ")
                .map(|x| x.1)
                .ok_or_else(|| invalid("missing parameter"))
        })
        .collect::<Result<Vec<_>>>()?;
    let valid = match (operation, types.as_slice(), result) {
        (
            "simd_add_wrap_u8x16" | "simd_add_sat_u8x16" | "simd_pshufb_u8x16",
            ["Vector<U8,16>", "Vector<U8,16>"],
            "Vector<U8,16>",
        )
        | (
            "simd_add_wrap_i16x8" | "simd_add_sat_i16x8",
            ["Vector<I16,8>", "Vector<I16,8>"],
            "Vector<I16,8>",
        )
        | (
            "simd_add_wrap_i32x4" | "simd_mul_wrap_i32x4" | "simd_haddpd_bits_i32x4",
            ["Vector<I32,4>", "Vector<I32,4>"],
            "Vector<I32,4>",
        )
        | ("simd_crc32c_u32", ["U32", "U32"], "U32")
        | ("simd_extrq_u64", ["U64", "U8", "U8"], "U64")
        | ("sqrt_f16", ["F16"], "F16")
        | ("from_f32_f16", ["F32"], "F16")
        | ("to_f32_f16", ["F16"], "F32") => true,
        _ => false,
    };
    if !valid {
        return Err(invalid("unsupported instruction interface or type"));
    }
    Ok((
        types
            .into_iter()
            .map(parse_body_type_annotation)
            .collect::<Result<_>>()?,
        parse_body_type_annotation(result)?,
    ))
}

pub fn project(
    prototype: &str,
    reference: PackageCall,
    provider: &str,
) -> Result<(NamedFunctionText, AstEnvelope)> {
    let (parameters, result) = shape(&reference, provider)?;
    let (args, out) = prototype
        .strip_prefix('(')
        .and_then(|p| p.split_once(") -> "))
        .ok_or_else(|| invalid("invalid forwarding prototype"))?;
    let mut names = Vec::new();
    let actual = args
        .split(", ")
        .map(|a| {
            let (name, ty) = a
                .split_once(": ")
                .ok_or_else(|| invalid("missing forwarding parameter"))?;
            syn::parse_str::<syn::Ident>(name).map_err(|_| invalid("invalid forwarding name"))?;
            names.push(name);
            parse_body_type_annotation(ty)
        })
        .collect::<Result<Vec<_>>>()?;
    if actual != parameters || parse_body_type_annotation(out)? != result {
        return Err(invalid("instruction call type mismatch"));
    }
    let text = format!(
        "{{ {}({}) }}",
        reference.qualified_interface.replace('.', "::"),
        names.join(", ")
    );
    let value = Expression::PackageCall {
        reference: reference.clone(),
        signature: PackageCallSignature::Instruction {
            instruction_signature: provider.into(),
        },
        arguments: (0..names.len())
            .map(|id| Expression::Binding { id: id as _ })
            .collect(),
    };
    let body = ScalarBody {
        callable_form: Default::default(),
        callable_kind: Default::default(),
        parameters,
        result,
        statements: vec![Statement::Return { value }],
    };
    body.validate()?;
    Ok((
        NamedFunctionText {
            version: TEXT_VERSION,
            text,
            primitive_reference: None,
            adapter_reference: None,
            vector_clone_trap: None,
            package_references: vec![reference],
            scalar_signature: Some(prototype.into()),
            scalar_references: vec![],
            record_field_type: None,
            record_constructor_type_hash: None,
        },
        AstEnvelope {
            encoding_version: AST_ENCODING_VERSION,
            body,
        },
    ))
}

pub fn provider_signature(prototype: &str, name: &str) -> Result<String> {
    if crate::unified_imports::interface_parts(name)?
        .1
        .starts_with("simd_")
    {
        Ok(format!(
            "(operand:{}",
            prototype
                .split_once(':')
                .ok_or_else(|| invalid("missing operand"))?
                .1
        ))
    } else {
        Ok(prototype.into())
    }
}

pub(super) fn replay(named: &NamedFunctionText, contract: &str) -> Result<serde_json::Value> {
    let [reference] = named.package_references.as_slice() else {
        return Err(invalid("missing instruction requirement"));
    };
    let prototype = named
        .scalar_signature
        .as_deref()
        .ok_or_else(|| invalid("missing instruction signature"))?;
    let (expected, body) = project(
        prototype,
        reference.clone(),
        &provider_signature(prototype, &reference.qualified_interface)?,
    )?;
    if expected != *named || reference.required_contract_hash != contract {
        return Err(invalid("wrong instruction reference or contract"));
    }
    Ok(serde_json::to_value(body)?)
}
