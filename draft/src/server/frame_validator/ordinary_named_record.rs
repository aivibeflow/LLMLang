//! Test the isolated named record codec against the exact validator package.

use super::ordinary_named_replay::resolve;
use crate::{hash, native, validation, Package, Result};
use llmlang_spg::{
    canonical_ast::{AstEnvelope, BOOTSTRAP_LENGTH_CONTRACT},
    named_function_text::ordinary_validator::{
        decode_candidate, encode_candidate, CandidateScope, OWNER,
    },
    semantic_identity::SemanticFunction,
    FunctionSignature,
};

pub(super) struct CheckedRecord(Vec<u8>);

impl CheckedRecord {
    pub(super) fn bytes(&self) -> &[u8] {
        &self.0
    }
}

pub(super) fn check(
    text: &str,
    signature: &FunctionSignature,
    expected: &AstEnvelope,
    package: &Package,
    providers: &[crate::obligations::ResolvedCall; 4],
) -> Result<CheckedRecord> {
    let scope = CandidateScope {
        owner: OWNER,
        manifest: &package.manifest,
        target: native::LINUX_X86_64,
    };
    let signature_hash = package
        .clone()
        .stage_function_signature(&signature.typed)
        .map_err(validation)?;
    let selected = |reference: &_| resolve(package, providers, reference);
    let (function, wire) =
        encode_candidate(scope, &signature_hash, text, selected).map_err(validation)?;
    let decoded = decode_candidate(scope, &wire, selected).map_err(validation)?;
    let row = function.to_row().map_err(validation)?;
    assert_eq!(decoded.to_row().map_err(validation)?, row);
    assert_eq!(decoded.canonical_body, serde_json::to_value(expected)?);
    assert_eq!(
        decoded
            .named_text
            .as_ref()
            .expect("named-only validator record")
            .text,
        text
    );

    let (_, reformatted) = encode_candidate(scope, &signature_hash, &format!("{text}\n"), selected)
        .map_err(validation)?;
    assert_eq!(reformatted, wire);

    let wrong_owner = CandidateScope {
        owner: "stdlib",
        ..scope
    };
    assert!(encode_candidate(wrong_owner, &signature_hash, text, selected).is_err());
    assert!(decode_candidate(wrong_owner, &wire, selected).is_err());
    let wrong_target = CandidateScope {
        target: native::MACOS_AARCH64,
        ..scope
    };
    assert!(encode_candidate(wrong_target, &signature_hash, text, selected).is_err());
    assert!(decode_candidate(wrong_target, &wire, selected).is_err());
    let portable = CandidateScope {
        target: ("", ""),
        ..scope
    };
    assert!(decode_candidate(portable, &wire, selected).is_err());

    let mut rekeyed_target = SemanticFunction::new(
        &signature_hash,
        function.canonical_body.clone(),
        BOOTSTRAP_LENGTH_CONTRACT,
        native::MACOS_AARCH64.0,
        native::MACOS_AARCH64.1,
    )
    .map_err(validation)?;
    rekeyed_target.named_text = function.named_text.clone();
    assert!(rekeyed_target.to_row().is_err());
    let mut rekeyed_signature = SemanticFunction::new(
        &"ab".repeat(32),
        function.canonical_body.clone(),
        BOOTSTRAP_LENGTH_CONTRACT,
        native::LINUX_X86_64.0,
        native::LINUX_X86_64.1,
    )
    .map_err(validation)?;
    rekeyed_signature.named_text = function.named_text.clone();
    assert!(rekeyed_signature.to_row().is_err());

    // The unified record uses field 3 for AST. Even an empty second
    // representation must be rejected when named text is present.
    let mut mixed = wire.clone();
    mixed.extend([0x1a, 0]);
    assert!(decode_candidate(scope, &mixed, selected).is_err());
    let mut unknown = wire.clone();
    unknown.extend([0x78, 0]);
    assert!(decode_candidate(scope, &unknown, selected).is_err());
    assert!(decode_candidate(scope, &wire, |_| Ok(None)).is_err());

    let wrong_pin = text.replacen(BOOTSTRAP_LENGTH_CONTRACT, &"aa".repeat(32), 1);
    assert_ne!(wrong_pin, text);
    assert!(encode_candidate(scope, &signature_hash, &wrong_pin, selected).is_err());
    let stored = llmlang_spg::unified_record_proto_json(
        &package.manifest,
        "functions",
        &function.impl_hash,
        &row,
    ).map_err(validation)?;
    assert_eq!(stored["canonicalBody"], text);
    let mut unnamed = function.clone();
    unnamed.named_text = None;
    let refused = llmlang_spg::unified_record_proto_json(
        &package.manifest, "functions", &unnamed.impl_hash, &unnamed.to_row().map_err(validation)?,
    ).expect_err("unnamed borrowed validator cannot use the named record codec");
    assert!(refused.to_string().contains("comparison-only"), "{refused}");
    let mut transient = package.clone();
    transient.stage_function_signature(&signature.typed).map_err(validation)?;
    crate::frame_validator::ordinary_output::check_controls(&transient, &row)?;

    println!(
        "Exact Linux ordinary validator named Protobuf comparison {}",
        hash(&wire)?
    );
    Ok(CheckedRecord(wire))
}
