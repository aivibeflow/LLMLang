//! Independently replay the ordinary candidate's formatted text against its package.

use crate::{validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{
        encode_body, ordinary_validator_source, validator_calls_source::ResolvedCall as SourceCall,
        ArgumentRole, AstEnvelope, BodyType, DirectCall, DirectCallSignature, ScalarCallSignature,
        ScalarType, ACTIVE_BOOTSTRAP_SIGNED_READ,
    },
    FunctionSignature,
};
use syn::Block;

/// The callers already checked the exact provider bodies and declarations.
/// Read the resolved type signature from those package rows for each use.
pub(super) fn resolve(
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
    reference: &DirectCall,
) -> llmlang_spg::Result<Option<SourceCall>> {
    let Some(provider) = providers.iter().find(|provider| {
        provider.callee_impl_hash == reference.impl_hash
            && provider.required_contract_hash == reference.required_contract_hash
            && provider.binding.is_none()
    }) else {
        return Ok(None);
    };
    let invalid = |message: &str| llmlang_spg::Error::Invalid(message.into());
    let row = package.tables["functions"]
        .get(&provider.callee_impl_hash)
        .ok_or_else(|| invalid("missing resolved validator provider row"))?;
    let signature = package.function_signature(row)?;
    let read_type = |value: &serde_json::Value| {
        let spelling = value
            .as_str()
            .ok_or_else(|| invalid("missing provider type"))?;
        llmlang_spg::canonical_ast::parse_body_type_annotation(spelling)
    };
    let parameters = signature.typed["parameters"]
        .as_array()
        .ok_or_else(|| invalid("missing validator provider parameters"))?
        .iter()
        .map(|parameter| read_type(&parameter["type"]))
        .collect::<llmlang_spg::Result<Vec<_>>>()?;
    let result = read_type(&signature.typed["result"])?;
    let call_signature = match (parameters.as_slice(), &result) {
        (
            [BodyType::Scalar(ScalarType::I32), BodyType::Scalar(ScalarType::I32)],
            BodyType::Scalar(ScalarType::I32),
        ) => ScalarCallSignature {
            parameters: vec![ScalarType::I32; 2],
            result: ScalarType::I32,
        }
        .into(),
        ([BodyType::Scalar(ScalarType::I32)], BodyType::Scalar(ScalarType::I32)) => {
            ScalarCallSignature {
                parameters: vec![ScalarType::I32],
                result: ScalarType::I32,
            }
            .into()
        }
        _ => DirectCallSignature::borrowed(parameters, result)?,
    };
    Ok(Some(SourceCall {
        reference: DirectCall {
            impl_hash: provider.callee_impl_hash.clone(),
            required_contract_hash: provider.required_contract_hash.clone(),
        },
        signature: call_signature,
    }))
}

pub(super) fn check(
    text: &str,
    signature: &FunctionSignature,
    expected: &AstEnvelope,
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
) -> Result<()> {
    let parse = |text: &str| syn::parse_str::<Block>(text).map_err(validation);
    let syntax = parse(text)?;
    let projected = ordinary_validator_source::project(signature, &syntax, |reference| {
        resolve(package, providers, reference)
    })
    .map_err(validation)?;
    let bytes = |ast: &AstEnvelope| -> Result<_> {
        encode_body(&serde_json::to_value(ast)?).map_err(validation)
    };
    assert_eq!(bytes(&projected)?, bytes(expected)?);
    let body_hash = projected.body.body_hash().map_err(validation)?;
    assert_eq!(
        body_hash,
        "8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65",
    );

    assert!(
        ordinary_validator_source::project(signature, &syntax, |reference| {
            if reference.impl_hash == ACTIVE_BOOTSTRAP_SIGNED_READ {
                Ok(None)
            } else {
                resolve(package, providers, reference)
            }
        })
        .is_err()
    );
    assert!(
        ordinary_validator_source::project(signature, &syntax, |reference| {
            let mut resolved = resolve(package, providers, reference)?;
            if let Some(SourceCall {
                signature: DirectCallSignature::Borrowed { argument_roles, .. },
                ..
            }) = resolved.as_mut()
            {
                argument_roles[0] = ArgumentRole::Value;
            }
            Ok(resolved)
        })
        .is_err()
    );

    let changed_bound = text.replacen("2_147_483_647", "2_147_483_648", 1);
    assert_ne!(changed_bound, text);
    assert!(
        ordinary_validator_source::project(signature, &parse(&changed_bound)?, |reference| {
            resolve(package, providers, reference)
        })
        .is_err()
    );
    println!("Exact ordinary validator named replay {body_hash}");
    Ok(())
}
