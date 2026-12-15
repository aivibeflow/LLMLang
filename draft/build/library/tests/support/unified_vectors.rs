//! U017 / AG-7 fixed vectors. Run alongside
//! `python3 -B tools/check_unified_vectors.py`. Each implementation
//! computes its side from the same example, independently of the other.

use super::complete_unified_package;
use llmlang_spg::canonical_ast::{
    decode_body, encode_body, AuthoredCapture, AuthoredExpression, AuthoredStatement, BodyType,
    CaptureMode, DirectCall, ScalarBody, ScalarCallSignature, ScalarType,
};
use llmlang_spg::selected_manifest::SelectedManifest;
use llmlang_spg::semantic_identity::SemanticFunction;
use llmlang_spg::{
    content_hash, load, save, Graph, Index, LoadOptions, SaveOptions, SUPPORTED_LANGUAGE_VERSIONS,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;

fn vectors() -> Value {
    serde_json::from_str(include_str!("unified_vectors.json")).unwrap()
}

/// Compare protobuf bytes before compression. The frame length, Content Hash
/// and index offset come from the actual writer, not a second Rust encoder.
fn wire_hash(dump: &[u8], offset: u64, hash: &str) -> String {
    let frame = &dump[usize::try_from(offset).unwrap()..];
    let compressed = u32::from_le_bytes(frame[0..4].try_into().unwrap()) as usize;
    let length = i32::from_le_bytes(frame[4..8].try_into().unwrap());
    assert_eq!(hex::encode(&frame[8..40]), hash);
    let bytes = lz4::block::decompress(&frame[40..40 + compressed], Some(length)).unwrap();
    assert_eq!(bytes.len(), length as usize);
    hex::encode(Sha256::digest(bytes))
}

#[test]
fn function_version_and_stamped_frames_match_the_reference() {
    let expected = vectors();
    let mut package = complete_unified_package();
    // The storage fixture uses an opaque kind. Use the caller-only
    // obligation here to exercise graph admission on the saved rows too.
    let obligations = package.tables.get_mut("verification_obligations").unwrap();
    obligations.values_mut().next().unwrap()["kind"] = json!("body_conformance");
    let functions = package.tables.get_mut("functions").unwrap();
    let portable = functions
        .values()
        .find(|row| row["arch"] == "")
        .unwrap()
        .clone();
    // Additional unselected functions exercise the portable, partial and
    // exact scope encodings without silently extending the publication.
    for (arch, os, value) in [
        ("x86_64", "", 42),
        ("", "linux", 42),
        ("x86_64", "linux", 42),
        ("aarch64", "macos", 42),
        ("", "", i64::MAX),
    ] {
        let mut ast = portable["canonical_body"].clone();
        ast["body"]["statements"][0]["value"]["value"] = json!(value);
        let function = SemanticFunction::new(
            portable["function_signature_hash"].as_str().unwrap(),
            ast,
            portable["provided_contract_hash"].as_str().unwrap(),
            arch,
            os,
        )
        .unwrap();
        assert!(functions
            .insert(function.impl_hash.clone(), function.to_row().unwrap())
            .is_none());
    }
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("unified");
    save(&path, &package, SaveOptions::default()).unwrap();
    let reloaded = load(&path, SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap();
    assert_eq!(package, reloaded);
    Graph::from_named_package(&reloaded, Some("example.pkg")).unwrap();

    for table in [
        "functions",
        "versions",
        "bindings",
        "structure_bindings",
        "exports",
    ] {
        let rows = &reloaded.tables[table];
        let index: Index =
            serde_json::from_slice(&fs::read(path.join(format!("{table}.index.json"))).unwrap())
                .unwrap();
        let dump = fs::read(path.join(format!("{table}.dump"))).unwrap();
        let records = if table == "functions" {
            expected[table].as_array().unwrap().as_slice()
        } else {
            std::slice::from_ref(&expected[table])
        };
        assert_eq!(rows.len(), records.len(), "{table}");
        assert_eq!(index.len(), rows.len(), "{table}");
        for ((key, row), vector) in rows.iter().zip(records) {
            assert_eq!(vector["key"], key.as_str(), "{table} key");
            if table == "functions" {
                assert_eq!(row["body_hash"], vector["body_hash"], "{key}");
            }
            let hash = content_hash(key, row).unwrap();
            assert_eq!(vector["content_hash"], hash, "{table} content {key}");
            assert_eq!(
                vector["protobuf_sha256"],
                wire_hash(&dump, index[&hash], &hash),
                "{table} wire {key}"
            );
        }
    }
}

#[test]
fn field_order_is_irrelevant_before_encoding_and_strict_on_the_wire() {
    let package = complete_unified_package();
    let expected = vectors();
    let version = &expected["versions"]["key"];
    let claim = &package.tables["versions"][version.as_str().unwrap()]["selected_manifest"];
    let mut selected: SelectedManifest = serde_json::from_value(claim.clone()).unwrap();
    selected.roots.reverse();
    selected.imports.reverse();
    selected.static_variables.reverse();
    assert_eq!(selected.projection().unwrap(), *claim);
    assert_eq!(selected.version_hash().unwrap(), *version);

    for (key, row) in &package.tables["functions"] {
        let ast = &row["canonical_body"];
        let fields = ast
            .as_object()
            .unwrap()
            .iter()
            .rev()
            .map(|(name, value)| format!(r#""{name}":{value}"#))
            .collect::<Vec<_>>()
            .join(",");
        let reversed = format!("{{{fields}}}");
        let mut reordered = row.clone();
        reordered["canonical_body"] = serde_json::from_str(&reversed).unwrap();
        let function = SemanticFunction::from_row(key, &reordered).unwrap();
        let encoded = encode_body(&function.canonical_body).unwrap();
        assert_eq!(decode_body(&encoded).unwrap(), *ast);
        assert!(decode_body(reversed.as_bytes()).is_err());
    }
}

fn capture(parameter: &str, local: &str, mode: CaptureMode, callee: &str) -> String {
    use AuthoredExpression::{Closure, Name};
    use AuthoredStatement::{Block, Discard, Let, Return};
    let word = BodyType::Scalar(ScalarType::I64);
    let call = AuthoredExpression::DirectCall {
        reference: DirectCall {
            impl_hash: callee.repeat(16),
            required_contract_hash: "22bb".repeat(16),
        },
        signature: ScalarCallSignature {
            parameters: vec![ScalarType::I64],
            result: ScalarType::I64,
        },
        arguments: vec![Name(parameter.into())],
    };
    ScalarBody::normalize(
        &[(parameter.into(), word.clone())],
        word.clone(),
        &[
            Block(vec![Let {
                name: local.into(),
                ty: word.clone(),
                initializer: Name(parameter.into()),
            }]),
            Discard(Closure {
                captures: vec![AuthoredCapture {
                    name: parameter.into(),
                    mode,
                }],
                parameters: vec![],
                result: word,
                statements: vec![Return(call)],
            }),
            Return(Name(parameter.into())),
        ],
    )
    .unwrap()
    .body_hash()
    .unwrap()
}

#[test]
fn scoped_capture_ownership_and_exact_references_match_the_reference() {
    let hashes = &vectors()["captures"];
    for (name, local) in [("x", "x"), ("arg", "tmp")] {
        assert_eq!(
            capture(name, local, CaptureMode::Shared, "11aa"),
            hashes["shared"]
        );
        assert_eq!(
            capture(name, local, CaptureMode::Owned, "11aa"),
            hashes["owned"]
        );
        assert_eq!(
            capture(name, local, CaptureMode::Shared, "33cc"),
            hashes["repinned"]
        );
    }
}
