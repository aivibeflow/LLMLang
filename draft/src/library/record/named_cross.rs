//! Host-codec comparison only. Inputs are the checked-in named wire rows,
//! never ASTs exported by the other host. No selected code is executed.
use super::{decode_unified_function_row, wire};
use crate::semantic_identity::{body_hash, implementation_hash};
use prost::Message;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::Write, path::Path};

type Record = wire::SemanticFunctionRecord;

fn replay(path: &str, raw: &[u8]) -> Value {
    let record = Record::decode(raw).unwrap();
    assert!(record.canonical_body.is_none());
    let named = record.canonical_text.as_ref().unwrap();
    assert_eq!(named.version, Some(1));
    // The strict reader re-encodes the reconstructed function and compares
    // it byte for byte with raw, including ordered references and scope.
    let (pin, row) = decode_unified_function_row(raw).unwrap();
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
        implementation_hash(&signature, &body, &contract, &arch, &os).unwrap(),
        pin
    );

    let mut rejected = Vec::new();
    let mut reject = |label: &str, alter: &dyn Fn(&mut Record)| {
        let mut bad = record.clone();
        alter(&mut bad);
        let wire = bad.encode_to_vec();
        assert_ne!(raw, wire, "{path} {pin} {label}");
        assert!(
            decode_unified_function_row(&wire).is_err(),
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

#[test]
#[ignore = "cross-host comparison of the selected named product and fixtures"]
fn selected_named_codec() {
    let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let ledger: Value = serde_json::from_slice(
        &std::fs::read(draft.join("reports/implementation-074-named-catalog.json")).unwrap(),
    )
    .unwrap();
    let mut output: Box<dyn Write> = match std::env::var_os("LLMLANG_NAMED_REPLAY") {
        Some(file) => Box::new(std::fs::File::create_new(file).unwrap()),
        None => Box::new(std::io::sink()),
    };
    writeln!(
        output,
        "{}-{}",
        std::env::consts::ARCH,
        std::env::consts::OS
    )
    .unwrap();
    let mut total = 0;
    for (path, info) in ledger["selections"].as_object().unwrap() {
        if info["group"] == "labeled" {
            continue;
        }
        let dump = std::fs::read(draft.join(path).join("functions.dump")).unwrap();
        assert_eq!(info["functions_dump"], hex::encode(Sha256::digest(&dump)));
        let mut frames = dump.strip_prefix(crate::MAGIC).unwrap();
        let mut count = 0;
        while !frames.is_empty() {
            let size = u32::from_le_bytes(frames[..4].try_into().unwrap()) as usize;
            let length = u32::from_le_bytes(frames[4..8].try_into().unwrap()) as usize;
            assert!((1..=crate::MAX_RECORD).contains(&length));
            let (compressed, rest) = frames[crate::HEADER as usize..].split_at(size);
            let raw = lz4::block::decompress(compressed, Some(length as i32)).unwrap();
            assert_eq!(raw.len(), length);
            writeln!(output, "{}", replay(path, &raw)).unwrap();
            frames = rest;
            count += 1;
        }
        assert_eq!(info["rows"], count, "{path}");
        total += count;
    }
    assert_eq!(total, 440);
}
