//! Named Protobuf replay for the exact ordinary validator.

use super::{compound, NamedFunctionText, TEXT_VERSION};
use crate::{
    canonical_ast::{
        frame_validator::{ordinary_frame_body_hash, SIGNATURE},
        ordinary_validator_source,
        validator_calls_source::{expected_signature, ResolvedCall},
        AstEnvelope, DirectCall, empty_length_contract,
    },
    invalid, record,
    semantic_identity::SemanticFunction,
    FunctionSignature, Manifest, Result, CALLABLE_EFFECTS_LANGUAGE_VERSION,
};

pub const TARGET: (&str, &str) = ("x86_64", "linux");

#[derive(Clone, Copy)]
pub struct CandidateScope<'a> {
    pub owner: &'a str,
    pub manifest: &'a Manifest,
    pub target: (&'a str, &'a str),
}

pub(crate) fn exact_manifest() -> Manifest {
    Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: crate::language_component_registry_digest(),
        dependencies: Default::default(),
    }
}

fn check_scope(scope: CandidateScope<'_>) -> Result<()> {
    if scope.target != TARGET || !scope.owner.split('.').all(|part|
        syn::parse_str::<syn::Ident>(part).is_ok_and(|ident| ident == part))
    {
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
    // Match the projection order in NamedFunctionText::project_resolved.
    // Parameter names alone cannot select the validator's proof subject.
    text.scalar_signature.as_deref().is_some_and(|header| {
        header.ends_with(": U8) -> Bool") && !text.is_byte_program()
            && crate::parse_function_signature(&exact_manifest(), header)
                .is_ok_and(|sig| ordinary_validator_source::supports(&sig))
    })
}

fn header(text: &NamedFunctionText) -> Result<&str> {
    text.scalar_signature.as_deref().ok_or_else(|| invalid("missing validator signature"))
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
        || contract != empty_length_contract()
    {
        return Err(invalid("invalid ordinary validator named record metadata"));
    }
    let syntax = compound::parse(&text.text)?;
    compound::check_canonical(&syntax, &text.text)?;
    let body = ordinary_validator_source::project(signature, &syntax, resolve)?;
    if body.body.body_hash()? != ordinary_frame_body_hash() {
        return Err(invalid(
            "ordinary validator named replay changed its exact typed body",
        ));
    }
    Ok(body)
}

/// Pure record reconstruction uses only the schema's exact pins and types.
/// Package-level candidate handling must also check the resolved declarations.
pub(crate) fn wire_body(text: &NamedFunctionText, contract: &str) -> Result<AstEnvelope> {
    if let Some(body) = super::validator_member::wire(text, contract)? {
        return Ok(body);
    }
    schema_body(text, contract)
}

pub(super) fn schema_body(text: &NamedFunctionText, contract: &str) -> Result<AstEnvelope> {
    let signature = crate::parse_function_signature(&exact_manifest(), header(text)?)?;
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
    let Some(text) = function.named_text.as_ref().filter(|text| recognizes(text)) else {
        return Ok(());
    };
    if function.provided_contract_hash != empty_length_contract() {
        return Err(invalid("validator contract changed"));
    }
    if crate::source_member(&function.arch, &function.os) {
        let body: AstEnvelope = serde_json::from_value(function.canonical_body.clone())?;
        if header(text)? != SIGNATURE {
            return Err(invalid("source member validator declaration changed"));
        }
        super::validator_member::reference(&body.body, &function.os)?;
    } else if (function.arch.as_str(), function.os.as_str()) != TARGET
        || function.body_hash != ordinary_frame_body_hash()
        || function.provided_contract_hash != empty_length_contract()
    {
        return Err(invalid(
            "ordinary validator named record requires its exact Linux scope and identity",
        ));
    }
    crate::resolve_function_signature(
        &exact_manifest(),
        &function.function_signature_hash,
        header(text)?,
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
    encode_declared(scope, signature_hash, SIGNATURE, source, resolve)
}

/// Encode with the caller's exact declared signature, including its names.
pub fn encode_declared(
    scope: CandidateScope<'_>,
    signature_hash: &str,
    declaration: &str,
    source: &str,
    resolve: impl FnMut(&DirectCall) -> Result<Option<ResolvedCall>>,
) -> Result<(SemanticFunction, Vec<u8>)> {
    check_scope(scope)?;
    replay_declared(scope.manifest, signature_hash, declaration, source, resolve)
}

/// Linked replay uses the complete record and resolved providers. Its
/// package name is outside the semantic identity of this function.
pub fn replay_candidate(
    manifest: &Manifest,
    signature_hash: &str,
    source: &str,
    resolve: impl FnMut(&DirectCall) -> Result<Option<ResolvedCall>>,
) -> Result<(SemanticFunction, Vec<u8>)> {
    replay_declared(manifest, signature_hash, SIGNATURE, source, resolve)
}

/// Reconstruct the named record using the selected declaration and its digest.
pub fn replay_declared(
    manifest: &Manifest,
    signature_hash: &str,
    declaration: &str,
    source: &str,
    resolve: impl FnMut(&DirectCall) -> Result<Option<ResolvedCall>>,
) -> Result<(SemanticFunction, Vec<u8>)> {
    check_manifest(manifest)?;
    let signature = crate::resolve_function_signature(manifest, signature_hash, declaration)?;
    let text = named_with_declaration(source, declaration)?;
    let body = replay(&text, &signature, empty_length_contract(), resolve)?;
    let function = SemanticFunction::from_projection(
        signature_hash,
        serde_json::to_value(body)?,
        empty_length_contract(),
        TARGET.0,
        TARGET.1,
        Some(text),
    )?;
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
        header(text)?,
    )?;
    let replayed = replay(text, &signature, &function.provided_contract_hash, resolve)?;
    if serde_json::to_value(replayed)? != function.canonical_body {
        return Err(invalid(
            "ordinary validator record disagrees with its selected providers",
        ));
    }
    Ok(function)
}

pub(super) fn named(source: &str) -> Result<NamedFunctionText> {
    named_with_declaration(source, SIGNATURE)
}

fn named_with_declaration(source: &str, declaration: &str) -> Result<NamedFunctionText> {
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
        scalar_signature: Some(declaration.into()),
        scalar_references: Vec::new(),
        record_field_type: None,
        record_constructor_type_hash: None,
    };
    Ok(text)
}
