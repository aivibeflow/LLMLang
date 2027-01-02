//! Host-codec comparison only. Inputs are the checked-in named wire rows,
//! never ASTs exported by the other host. No selected code is executed.
use super::wire;
use crate::semantic_identity::{body_hash, record_implementation_hash};
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::Write,
    path::Path,
};

type Record = wire::SemanticFunctionRecord;

fn replay(path: &str, raw: &[u8], signatures: &crate::Rows) -> Value {
    let decode = |bytes: &[u8]| crate::decode_unified_row("functions", bytes, Some(signatures));
    let record = Record::decode(raw).unwrap();
    assert!(record.canonical_body.is_none());
    let named = record.canonical_text.as_ref().unwrap();
    assert_eq!(named.version, Some(1));
    // The strict reader re-encodes the reconstructed function and compares
    // it byte for byte with raw, including ordered references and scope.
    let (pin, row) = decode(raw).unwrap();
    let ast = &row["canonical_body"];
    let bytes = crate::canonical_ast::encode_body(ast).unwrap();
    let body = body_hash(ast).unwrap();
    assert_eq!(record.body_hash.as_ref(), Some(&body));
    let scope = |item: &Option<String>| item.clone().unwrap();
    let signature = scope(&record.function_signature_hash);
    let contract = scope(&record.provided_contract_hash);
    let arch = scope(&record.arch);
    let os = scope(&record.os);
    assert_eq!(
        record_implementation_hash(
            &signature, &body, &contract, &arch, &os,
            Some(&serde_json::from_value(row["named_text"].clone()).unwrap()),
        ).unwrap(),
        pin
    );

    let mut rejected = Vec::new();
    let mut reject = |label: &str, alter: &dyn Fn(&mut Record)| {
        let mut bad = record.clone();
        alter(&mut bad);
        let wire = bad.encode_to_vec();
        assert_ne!(raw, wire, "{path} {pin} {label}");
        assert!(
            decode(&wire).is_err(),
            "{path} {pin} {label}"
        );
        rejected.push(label.to_owned());
    };
    reject("missing_version", &|r| {
        r.canonical_text.as_mut().unwrap().version = None
    });
    reject("unknown_version", &|r| {
        r.canonical_text.as_mut().unwrap().version = Some(2)
    });
    reject("stale_body", &|r| r.body_hash = Some("ab".repeat(32)));
    reject("stale_impl", &|r| r.impl_hash = Some("cd".repeat(32)));
    if !named.package_references.is_empty() {
        reject("package", &|r| {
            r.canonical_text
                .as_mut()
                .unwrap()
                .package_references
                .clear()
        });
    }
    if !named.scalar_references.is_empty() {
        reject("scalar", &|r| {
            r.canonical_text.as_mut().unwrap().scalar_references.clear()
        });
    }
    if named.adapter_reference.is_some() {
        reject("adapter", &|r| {
            r.canonical_text.as_mut().unwrap().adapter_reference = None
        });
    }
    if named.vector_clone_trap.is_some() {
        reject("trap", &|r| {
            r.canonical_text.as_mut().unwrap().vector_clone_trap = None
        });
    }
    json!({
        "path": path, "pin": pin, "signature": signature, "body": body, "contract": contract,
        "arch": arch, "os": os, "source": named.text, "canonical": String::from_utf8(bytes).unwrap(),
        "wire": hex::encode(Sha256::digest(raw)), "rejected": rejected
    })
}

/// The product registry supplies exact publication pins. Focused fixtures
/// have their own entries in the active named-record registry.
pub(crate) fn registered_profiles() -> BTreeMap<String, Value> {
    let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let load = |file: &str| -> Value {
        let path = draft.join("build/server/tests/fixtures").join(file);
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
    };
    let maintained = load("maintained_feature_profiles.json");
    let pins = maintained["pins"].as_object().unwrap();
    assert!(!pins.is_empty());
    let profiles: BTreeMap<String, Value> =
        serde_json::from_value(load("active_named_profiles.json")).unwrap();
    for (path, pin) in pins {
        assert!(path.starts_with("packages/") || path.starts_with("examples/"));
        assert_eq!(pin, &profiles[path]["version"], "{path}");
    }
    for path in profiles.keys() {
        assert!(pins.contains_key(path) || path.starts_with("build/server/tests/fixtures/"), "{path}");
    }
    profiles
}

#[test]
#[ignore = "cross-host comparison of the selected named product and fixtures"]
fn selected_named_codec() {
    let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut output: Box<dyn Write> = match std::env::var_os("LLMLANG_NAMED_REPLAY") {
        Some(file) => {
            // Check the codec host itself, independently of each row's target.
            let bits = match (std::env::consts::ARCH, std::env::consts::OS) {
                ("x86_64" | "aarch64", "linux") => 64,
                ("x86", "linux") => 32,
                host => panic!("unexpected named codec replay host {host:?}"),
            };
            assert_eq!(usize::BITS, bits);
            assert_eq!(std::mem::align_of::<usize>(), std::mem::size_of::<usize>());
            assert_eq!(1u16.to_ne_bytes(), [1, 0]);
            Box::new(std::fs::File::create_new(file).unwrap())
        }
        None => Box::new(std::io::sink()),
    };
    writeln!(
        output,
        "{}-{}",
        std::env::consts::ARCH,
        std::env::consts::OS
    )
    .unwrap();
    for (path, profile) in registered_profiles() {
        // Replay every original and mutated row against the owning publication's
        // retained prototypes. Each host reads them from its own checkout.
        let root = draft.join(&path);
        let (manifest, wire) = crate::read_manifest(&root, &[crate::CALLABLE_EFFECTS_LANGUAGE_VERSION]).unwrap();
        let signatures = crate::function_signatures_for(&root, &manifest, wire, "functions").unwrap().unwrap();
        let dump = std::fs::read(root.join("functions.dump")).unwrap();
        let hash = hex::encode(Sha256::digest(&dump));
        let mut frames = dump.strip_prefix(crate::MAGIC).unwrap();
        let mut count = 0;
        while !frames.is_empty() {
            let size = u32::from_le_bytes(frames[..4].try_into().unwrap()) as usize;
            let length = u32::from_le_bytes(frames[4..8].try_into().unwrap()) as usize;
            assert!((1..=crate::MAX_RECORD).contains(&length));
            let (compressed, rest) = frames[crate::HEADER as usize..].split_at(size);
            let raw = lz4::block::decompress(compressed, Some(length as i32)).unwrap();
            assert_eq!(raw.len(), length);
            writeln!(output, "{}", replay(&path, &raw, &signatures)).unwrap();
            frames = rest;
            count += 1;
        }
        assert_eq!(profile["rows"], count, "{path}");
        assert_eq!(profile["functions_dump"], hash, "{path}");
    }
}
