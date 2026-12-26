//! Independently replay the ordinary candidate's formatted text against its package.

use crate::{validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{
        encode_body, ordinary_validator_source, validator_calls_source::ResolvedCall as SourceCall,
        ArgumentRole, AstEnvelope, DirectCallSignature, ACTIVE_BOOTSTRAP_SIGNED_READ,
    },
    FunctionSignature,
};
use syn::Block;


pub(super) use crate::frame_validator::ordinary_vir_preflight::resolve;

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
