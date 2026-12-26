//! Named Protobuf replay for the exact ordinary validator.

use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        frame_validator::{ORDINARY_BODY_HASH, SIGNATURE},
        ordinary_validator_source,
        validator_calls_source::{expected_signature, ResolvedCall},
        AstEnvelope, DirectCall, BOOTSTRAP_LENGTH_CONTRACT,
    },
    invalid, record,
    semantic_identity::SemanticFunction,
    FunctionSignature, Manifest, Result, CALLABLE_EFFECTS_LANGUAGE_VERSION,
};

pub const OWNER: &str = "bootstrap_rust_compiller";
pub const TARGET: (&str, &str) = ("x86_64", "linux");

#[derive(Clone, Copy)]
pub struct CandidateScope<'a> {
    pub owner: &'a str,
    pub manifest: &'a Manifest,
    pub target: (&'a str, &'a str),
}

fn exact_manifest() -> Manifest {
    Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    }
}

fn check_scope(scope: CandidateScope<'_>) -> Result<()> {
    if scope.owner != OWNER || scope.target != TARGET {
        return Err(invalid(
            "ordinary validator candidate requires its exact Linux owner and profile",
        ));
    }
    check_manifest(scope.manifest)
}

pub(crate) fn check_manifest(manifest: &Manifest) -> Result<()> {
    if *manifest != exact_manifest() {
        return Err(invalid("ordinary validator requires its exact callable-effects manifest"));
    }
    Ok(())
}

pub(crate) fn recognizes(text: &NamedFunctionText) -> bool {
    text.scalar_signature.as_deref() == Some(SIGNATURE)
}

fn replay(
    text: &NamedFunctionText,
    signature: &FunctionSignature,
    contract: &str,
    resolve: impl FnMut(&DirectCall) -> Result<Option<ResolvedCall>>,
) -> Result<AstEnvelope> {
    if !recognizes(text)
        || text.version != TEXT_VERSION
        || text.text.len() > crate::MAX_RECORD
        || text.primitive_reference.is_some()
        || text.adapter_reference.is_some()
        || text.vector_clone_trap.is_some()
        || !text.package_references.is_empty()
        || !text.scalar_references.is_empty()
        || text.record_field_type.is_some()
        || text.record_constructor_type_hash.is_some()
        || contract != BOOTSTRAP_LENGTH_CONTRACT
    {
        return Err(invalid("invalid ordinary validator named record metadata"));
    }
    let syntax = compound::parse(&text.text)?;
    compound::check_canonical(&syntax, &text.text)?;
    let body = ordinary_validator_source::project(signature, &syntax, resolve)?;
    if body.body.body_hash()? != ORDINARY_BODY_HASH {
        return Err(invalid(
            "ordinary validator named replay changed its exact typed body",
        ));
    }
    Ok(body)
}

/// Pure record reconstruction uses only the schema's exact pins and types.
/// Package-level candidate handling must also check the resolved declarations.
pub(super) fn wire_body(text: &NamedFunctionText, contract: &str) -> Result<AstEnvelope> {
    let signature = crate::parse_function_signature(&exact_manifest(), SIGNATURE)?;
    replay(text, &signature, contract, |reference| {
        Ok(expected_signature(reference).map(|signature| ResolvedCall {
            reference: reference.clone(),
            signature,
        }))
    })
}

/// The wire has target columns and a signature pin, with no owner column.
/// Owner validation belongs to the explicit candidate entry points.
pub(crate) fn check_function_scope(function: &SemanticFunction) -> Result<()> {
    if !function.named_text.as_ref().is_some_and(recognizes) {
        return Ok(());
    }
    if (function.arch.as_str(), function.os.as_str()) != TARGET
        || function.body_hash != ORDINARY_BODY_HASH
        || function.provided_contract_hash != BOOTSTRAP_LENGTH_CONTRACT
    {
        return Err(invalid(
            "ordinary validator named record requires its exact Linux scope and identity",
        ));
    }
    crate::resolve_function_signature(
        &exact_manifest(),
        &function.function_signature_hash,
        SIGNATURE,
    )?;
    Ok(())
}

/// Encode an isolated candidate record using a caller-validated package
/// resolver. This operation does not stage or publish a package.
pub fn encode_candidate(
    scope: CandidateScope<'_>,
    signature_hash: &str,
    source: &str,
    resolve: impl FnMut(&DirectCall) -> Result<Option<ResolvedCall>>,
) -> Result<(SemanticFunction, Vec<u8>)> {
    check_scope(scope)?;
    let signature = crate::resolve_function_signature(scope.manifest, signature_hash, SIGNATURE)?;
    if source.len() > crate::MAX_RECORD {
        return Err(invalid("oversized ordinary validator source"));
    }
    let text = NamedFunctionText {
        version: TEXT_VERSION,
        text: compound::render(&compound::parse(source)?)?,
        primitive_reference: None,
        adapter_reference: None,
        vector_clone_trap: None,
        package_references: Vec::new(),
        scalar_signature: Some(SIGNATURE.into()),
        scalar_references: Vec::new(),
        record_field_type: None,
        record_constructor_type_hash: None,
    };
    let body = replay(&text, &signature, BOOTSTRAP_LENGTH_CONTRACT, resolve)?;
    let mut function = SemanticFunction::new(
        signature_hash,
        serde_json::to_value(body)?,
        BOOTSTRAP_LENGTH_CONTRACT,
        scope.target.0,
        scope.target.1,
    )?;
    function.named_text = Some(text);
    let raw = record::encode_unified_function_row(&function.impl_hash, &function.to_row()?)?;
    Ok((function, raw))
}

/// Decode an isolated candidate record and replay the named source again
/// against the caller-validated package resolver.
pub fn decode_candidate(
    scope: CandidateScope<'_>,
    raw: &[u8],
    resolve: impl FnMut(&DirectCall) -> Result<Option<ResolvedCall>>,
) -> Result<SemanticFunction> {
    check_scope(scope)?;
    if raw.len() > crate::MAX_RECORD {
        return Err(invalid("oversized ordinary validator record"));
    }
    let (key, row) = record::decode_unified_function_row(raw)?;
    let function = SemanticFunction::from_row(&key, &row)?;
    let text = function
        .named_text
        .as_ref()
        .filter(|text| recognizes(text))
        .ok_or_else(|| invalid("ordinary validator candidate requires named Protobuf text"))?;
    let signature = crate::resolve_function_signature(
        scope.manifest,
        &function.function_signature_hash,
        SIGNATURE,
    )?;
    let replayed = replay(text, &signature, &function.provided_contract_hash, resolve)?;
    if serde_json::to_value(replayed)? != function.canonical_body {
        return Err(invalid(
            "ordinary validator record disagrees with its selected providers",
        ));
    }
    Ok(function)
}
