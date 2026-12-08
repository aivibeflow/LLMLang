use llmlang_spg::*;
use serde_json::json;
use std::{collections::BTreeMap, fs, path::Path};

const VERSIONS: &[&str] = &[llmlang_spg::LANGUAGE_VERSION];
const FIRST: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const SECOND: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const PROVIDED: &str = "2222222222222222222222222222222222222222222222222222222222222222";
const VERSION: &str = "3333333333333333333333333333333333333333333333333333333333333333";
const BINDING_DIGEST: &str = "4444444444444444444444444444444444444444444444444444444444444444";
const INTERFACE: &str = "5555555555555555555555555555555555555555555555555555555555555555";
const CONTRACT: &str = "6666666666666666666666666666666666666666666666666666666666666666";
const RULE: &str = "7777777777777777777777777777777777777777777777777777777777777777";
const STRUCTURE: &str = "8888888888888888888888888888888888888888888888888888888888888888";
const TYPE: &str = "9999999999999999999999999999999999999999999999999999999999999999";
const IDENTITY: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const LAYOUT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const OBLIGATION: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
const CONTEXT: &str = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
const TOOLCHAIN: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

fn fixture() -> Package {
    let mut package = Package::empty(Manifest {
        language_version: VERSIONS[0].into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::from([("stdlib".into(), "pinned-package".into())]),
    });
    let signature = package
        .stage_function_signature(&json!({"parameters": [], "result": "I64"}))
        .unwrap();
    let rows = package.tables.get_mut("functions").unwrap();
    rows.insert(
        SECOND.into(),
        json!({"impl_hash": SECOND, "function_signature_hash": signature, "canonical_body": "{ 2 }", "arch": "", "os": "", "provided_contract_hash": PROVIDED}),
    );
    rows.insert(
        FIRST.into(),
        json!({"impl_hash": FIRST, "function_signature_hash": signature, "canonical_body": "{ -9223372036854775808 }", "arch": "", "os": "", "provided_contract_hash": PROVIDED}),
    );
    package.tables.get_mut("versions").unwrap().insert(
        VERSION.into(),
        json!({"version_hash": VERSION, "version": "v", "binding_hash": BINDING_DIGEST}),
    );
    package
}

fn read(path: &Path, file: &str) -> Vec<u8> {
    fs::read(path.join(file)).unwrap()
}

#[test]
fn round_trip_binary_and_protojson() {
    let area = tempfile::tempdir().unwrap();
    let binary = area.path().join("binary");
    let with_text = area.path().join("with-text");
    let exported = area.path().join("exported");
    let package = fixture();
    save(&binary, &package, SaveOptions::default()).unwrap();
    save(
        &with_text,
        &package,
        SaveOptions {
            write_text_dump: true,
        },
    )
    .unwrap();
    let options = LoadOptions {
        write_text_dump: true,
        text_dump_dir: Some(&exported),
    };
    assert_eq!(load(&binary, VERSIONS, options).unwrap(), package);
    assert_eq!(
        load(&with_text, VERSIONS, LoadOptions::default()).unwrap(),
        package
    );
    assert_eq!(
        read(&binary, "manifest.json"),
        read(&with_text, "manifest.json")
    );
    for table in TABLES {
        for extension in ["dump", "index.json"] {
            let name = format!("{table}.{extension}");
            assert_eq!(read(&binary, &name), read(&with_text, &name));
        }
        let name = format!("{table}.json");
        assert!(!binary.join(&name).exists());
        assert_eq!(read(&with_text, &name), read(&exported, &name));
    }
    assert_eq!(read(&exported, "interfaces.json"), b"[]\n");
    let rows: serde_json::Value =
        serde_json::from_slice(&read(&exported, "functions.json")).unwrap();
    assert_eq!(rows[0]["implHash"], FIRST);
    assert!(rows[0].get("key").is_none());
    assert_eq!(rows[0]["canonicalBody"], "{ -9223372036854775808 }",);
    assert_eq!(rows[1]["implHash"], SECOND);
    assert_eq!(rows[1]["canonicalBody"], "{ 2 }");
    assert!(rows[1].get("key").is_none());
}

#[test]
fn exports_use_typed_declarations_and_reject_extra_fields() {
    let area = tempfile::tempdir().unwrap();
    let path = area.path().join("package");
    let key = format!("{VERSION}:{INTERFACE}");
    let mut package = fixture();
    let row = json!({
        "version_hash": VERSION,
        "interface_hash": INTERFACE,
        "declaration": {
            "abi": "linux-x86_64-sysv",
            "symbol": "llmlang_c_write",
            "signature": {"parameters": [null, {"name": "count", "alias": "size_t"}], "result": "ssize_t"}
        }
    });
    package.tables.get_mut("exports").unwrap().insert(key.clone(), row.clone());
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();

    let rows: serde_json::Value = serde_json::from_slice(&read(&path, "exports.json")).unwrap();
    assert_eq!(rows, json!([{
        "versionHash": VERSION,
        "interfaceHash": INTERFACE,
        "declaration": {
            "abi": "linux-x86_64-sysv",
            "symbol": "llmlang_c_write",
            "signature": {
                "parameters": [{}, {"name": "count", "type": "size_t"}],
                "result": {"type": "ssize_t"}
            }
        }
    }]));
    assert_eq!(load(&path, VERSIONS, LoadOptions::default()).unwrap(), package);
    let hash = content_hash(&key, &row).unwrap();
    assert_eq!(load_record(&path, VERSIONS, "exports", &hash, None).unwrap(), Some((key.clone(), row)));
    assert!(rebuild_index(&path, VERSIONS, "exports").unwrap().contains_key(&hash));

    package.tables.get_mut("exports").unwrap().get_mut(&key).unwrap()
        ["declaration"]["extra"] = json!({"free_form": true});
    let rejected = area.path().join("rejected");
    let error = save(&rejected, &package, SaveOptions::default()).unwrap_err();
    assert!(error.to_string().contains("unknown typed column extra"));
    assert!(!rejected.exists());
}

#[test]
fn constants_round_trip_and_require_a_supported_edition() {
    use llmlang_spg::{constant::Declaration, CALLABLE_EFFECTS_LANGUAGE_VERSION};

    let mut package = Package::empty(Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: Default::default(),
    });
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("package");
    let constant_hash = package.stage_constant("example.Max", &Declaration::Literal {
        kind: "U64".into(), value: json!(u64::MAX.to_string()),
    }).unwrap();
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();
    assert!(path.join("exports.dump").is_file());
    assert!(path.join("constants.dump").is_file());
    let manifest: serde_json::Value = serde_json::from_slice(&read(&path, "manifest.json")).unwrap();
    assert_eq!(manifest["profile"], "llmlang.spg.tables.v15");
    let versions = [CALLABLE_EFFECTS_LANGUAGE_VERSION];
    assert_eq!(load(&path, &versions, LoadOptions::default()).unwrap(), package);
    let digest = content_hash(&constant_hash, &package.tables["constants"][&constant_hash]).unwrap();
    let (key, row) = load_record(&path, &versions, "constants", &digest, None).unwrap().unwrap();
    assert_eq!(key, constant_hash);
    assert_eq!(row, package.tables["constants"][&constant_hash]);
    assert!(rebuild_index(&path, &versions, "constants").unwrap().contains_key(&digest));

    let rows: serde_json::Value = serde_json::from_slice(&read(&path, "constants.json")).unwrap();
    assert_eq!(rows[0]["constantHash"], constant_hash);
    assert_eq!(rows[0]["name"], "example.Max");

    let simd = directory.path().join("simd-constants");
    let mut simd_package = package.clone();
    simd_package.manifest.language_version = SIMD_LANGUAGE_VERSION.into();
    save(&simd, &simd_package, SaveOptions::default()).unwrap();
    assert_eq!(
        load(&simd, &[SIMD_LANGUAGE_VERSION], LoadOptions::default()).unwrap(),
        simd_package
    );

    let mut spoofed_manifest: serde_json::Value =
        serde_json::from_slice(&read(&simd, "manifest.json")).unwrap();
    spoofed_manifest["language_version"] = json!(LANGUAGE_VERSION);
    fs::write(simd.join("manifest.json"), serde_json::to_vec(&spoofed_manifest).unwrap()).unwrap();
    assert!(load(&simd, &[LANGUAGE_VERSION], LoadOptions::default()).unwrap_err()
        .to_string().contains("constants require the SIMD or callable-effects edition"));
    assert!(load_graph(&simd, &[LANGUAGE_VERSION], GraphLoadOptions::default()).unwrap_err()
        .to_string().contains("constants require the SIMD or callable-effects edition"));

    let mut duplicate = package.clone();
    let extra = llmlang_spg::constant::row("example.Max", &Declaration::Literal {
        kind: "U64".into(), value: json!("0"),
    }).unwrap();
    let extra_hash = extra["constant_hash"].as_str().unwrap().to_owned();
    duplicate.tables.get_mut("constants").unwrap().insert(extra_hash, extra);
    assert!(save(&directory.path().join("duplicate"), &duplicate, SaveOptions::default())
        .unwrap_err().to_string().contains("duplicate constant name example.Max"));

}

#[test]
fn compact_constants_round_trip_numeric_extremes_and_ordered_enum_payloads() {
    use llmlang_spg::{
        constant::{Declaration, Variant},
        structure::CopyPolicy,
        CALLABLE_EFFECTS_LANGUAGE_VERSION,
    };

    let mut package = Package::empty(Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    });
    for (name, kind, value) in [
        ("Minimum", "I64", json!(i64::MIN.to_string())),
        ("Maximum", "U64", json!(u64::MAX.to_string())),
        ("Zero", "U8", json!("0")),
        ("Off", "Bool", json!(false)),
    ] {
        package.stage_constant(
            &format!("example.{name}"),
            &Declaration::Literal { kind: kind.into(), value },
        ).unwrap();
    }
    package.stage_constant(
        "example.Decision",
        &Declaration::Enum {
            variants: vec![
                Variant { name: "Zebra".into(), payload: vec!["U64".into(), "I8".into()] },
                Variant { name: "Alpha".into(), payload: Vec::new() },
                Variant { name: "Middle".into(), payload: vec!["Bool".into(), "U16".into()] },
            ],
            copy_policy: CopyPolicy::Forbidden,
        },
    ).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("package");
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();
    let versions = [CALLABLE_EFFECTS_LANGUAGE_VERSION];
    assert_eq!(load(&path, &versions, LoadOptions::default()).unwrap(), package);
    load_graph(&path, &versions, GraphLoadOptions::default()).unwrap();

    let rows: Vec<serde_json::Value> = serde_json::from_slice(&read(&path, "constants.json")).unwrap();
    let declaration = |name| {
        &rows.iter().find(|row| row["name"] == name).unwrap()["canonicalDeclaration"]
    };
    assert_eq!(declaration("example.Minimum"), &json!({
        "literal": {"type": "I64", "signedValue": i64::MIN.to_string()},
    }));
    assert_eq!(declaration("example.Maximum"), &json!({
        "literal": {"type": "U64", "unsignedValue": u64::MAX.to_string()},
    }));
    assert_eq!(declaration("example.Zero"), &json!({
        "literal": {"type": "U8", "unsignedValue": "0"},
    }));
    assert_eq!(declaration("example.Off"), &json!({
        "literal": {"type": "BOOL", "boolValue": false},
    }));
    assert_eq!(declaration("example.Decision"), &json!({
        "enumeration": {
            "copyForbidden": true,
            "variants": [
                {"name": "Zebra", "payload": ["U64", "I8"]},
                {"name": "Alpha"},
                {"name": "Middle", "payload": ["BOOL", "U16"]},
            ],
        },
    }));
}

fn legacy_constant_message(hash: &str, name: &str, value: &str) -> Vec<u8> {
    use prost::encoding::{encode_key, encode_varint, WireType};

    fn field(message: &mut Vec<u8>, number: u32, bytes: &[u8]) {
        encode_key(number, WireType::LengthDelimited, message);
        encode_varint(bytes.len() as u64, message);
        message.extend_from_slice(bytes);
    }

    // Encode the previous field-4 Value schema independently of the current
    // writer. The Object requires lexicographically ordered keys.
    let mut object = Vec::new();
    for (key, value) in [("kind", "literal"), ("type", "U64"), ("value", value)] {
        let mut string_value = Vec::new();
        field(&mut string_value, 4, value.as_bytes());
        let mut entry = Vec::new();
        field(&mut entry, 1, key.as_bytes());
        field(&mut entry, 2, &string_value);
        field(&mut object, 1, &entry);
    }
    let mut declaration = Vec::new();
    field(&mut declaration, 6, &object);
    let mut row = Vec::new();
    field(&mut row, 2, hash.as_bytes());
    field(&mut row, 3, name.as_bytes());
    field(&mut row, 4, &declaration);
    row
}

#[test]
fn rejects_legacy_constant_wire_encoding() {
    use llmlang_spg::{constant::Declaration, CALLABLE_EFFECTS_LANGUAGE_VERSION};

    let mut package = Package::empty(Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: Default::default(),
    });
    let name = "example.Max";
    let value = u64::MAX.to_string();
    let hash = package.stage_constant(
        name, &Declaration::Literal { kind: "U64".into(), value: json!(value) },
    ).unwrap();
    let row = &package.tables["constants"][&hash];
    let digest = content_hash(&hash, row).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("package");
    save(&path, &package, SaveOptions { write_text_dump: true }).unwrap();
    let compact_dump = read(&path, "constants.dump");
    let versions = [CALLABLE_EFFECTS_LANGUAGE_VERSION];
    let compact_graph = load_graph(&path, &versions, GraphLoadOptions::default()).unwrap();
    let cache = BTreeMap::from([(digest.clone(), (hash.clone(), row.clone()))]);

    let verbose = legacy_constant_message(&hash, name, &value);
    let compressed = lz4::block::compress(
        &verbose, Some(lz4::block::CompressionMode::FAST(1)), false,
    ).unwrap();
    let compact_raw_size = u32::from_le_bytes(compact_dump[12..16].try_into().unwrap());
    assert!((compact_raw_size as usize) < verbose.len());
    let mut legacy_dump = b"LLSPG\x0b\r\n".to_vec();
    legacy_dump.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
    legacy_dump.extend_from_slice(&(verbose.len() as u32).to_le_bytes());
    legacy_dump.extend_from_slice(&hex::decode(&digest).unwrap());
    legacy_dump.extend_from_slice(&compressed);
    fs::write(path.join("constants.dump"), &legacy_dump).unwrap();
    assert!(load(&path, &versions, LoadOptions::default()).is_err());
    assert!(load_graph(&path, &versions, GraphLoadOptions::default()).is_err());
    assert!(load_graph(&path, &versions, GraphLoadOptions {
        previous: Some(&compact_graph), ..GraphLoadOptions::default()
    }).is_err());
    assert!(load_record(&path, &versions, "constants", &digest, Some(&cache)).is_err());
    assert!(rebuild_index(&path, &versions, "constants").is_err());

}

#[test]
fn random_access_cache_and_index_rebuild() {
    let area = tempfile::tempdir().unwrap();
    let path = area.path().join("package");
    let package = fixture();
    save(&path, &package, SaveOptions::default()).unwrap();
    let row = package.tables["functions"][SECOND].clone();
    let hash = content_hash(SECOND, &row).unwrap();
    let expected = Some((SECOND.into(), row.clone()));
    assert_eq!(
        load_record(&path, VERSIONS, "functions", &hash, None).unwrap(),
        expected
    );
    let index = read(&path, "functions.index.json");
    fs::remove_file(path.join("functions.index.json")).unwrap();
    rebuild_index(&path, VERSIONS, "functions").unwrap();
    assert_eq!(read(&path, "functions.index.json"), index);
    fs::remove_file(path.join("functions.dump")).unwrap();
    let cache = BTreeMap::from([(hash.clone(), (SECOND.into(), row))]);
    assert_eq!(
        load_record(&path, VERSIONS, "functions", &hash, Some(&cache)).unwrap(),
        expected
    );
    assert!(load_record(&path, VERSIONS, "functions", &hash, None).is_err());
}

#[test]
fn rejects_invalid_versions_indexes_and_frames() {
    let area = tempfile::tempdir().unwrap();
    let path = area.path().join("package");
    let output = area.path().join("text");
    let package = fixture();
    save(&path, &package, SaveOptions::default()).unwrap();
    assert!(load(&path, &["9.9.9"], LoadOptions::default()).is_err());
    let manifest = read(&path, "manifest.json");
    let mut incompatible: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
    incompatible["language_version"] = json!("0.1.0");
    fs::write(path.join("manifest.json"), incompatible.to_string()).unwrap();
    let error = load(&path, VERSIONS, LoadOptions::default()).unwrap_err();
    assert!(error
        .to_string()
        .contains("invalid manifest language_version"));
    incompatible["language_version"] = json!(VERSIONS[0]);
    incompatible["language_component_registry_digest"] = json!("sha256:unrecognized");
    fs::write(path.join("manifest.json"), incompatible.to_string()).unwrap();
    let error = load(&path, VERSIONS, LoadOptions::default()).unwrap_err();
    assert!(error
        .to_string()
        .contains("unknown language component registry digest"));
    for profile in ["v10", "v11", "v12", "v13", "v14"] {
        let old_manifest = String::from_utf8(manifest.clone())
            .unwrap()
            .replace("llmlang.spg.tables.v15", &format!("llmlang.spg.tables.{profile}"));
        fs::write(path.join("manifest.json"), old_manifest).unwrap();
        let hash = content_hash(FIRST, &package.tables["functions"][FIRST]).unwrap();
        for error in [
            load(&path, VERSIONS, LoadOptions::default()).unwrap_err(),
            load_graph(&path, VERSIONS, GraphLoadOptions::default()).err().unwrap(),
            load_record(&path, VERSIONS, "functions", &hash, None).unwrap_err(),
            rebuild_index(&path, VERSIONS, "functions").unwrap_err(),
        ] {
            assert!(error.to_string().contains("unsupported repository profile"), "{error}");
        }
    }
    fs::write(path.join("manifest.json"), b"{}").unwrap();
    assert!(load(&path, VERSIONS, LoadOptions::default()).is_err());
    fs::write(path.join("manifest.json"), manifest).unwrap();
    let hash = content_hash(FIRST, &package.tables["functions"][FIRST]).unwrap();
    fs::write(
        path.join("functions.index.json"),
        format!("{{\"{hash}\":999999}}\n"),
    )
    .unwrap();
    assert!(load_record(&path, VERSIONS, "functions", &hash, None).is_err());
    assert!(load(&path, VERSIONS, LoadOptions::default()).is_err());
    rebuild_index(&path, VERSIONS, "functions").unwrap();
    let mut dump = read(&path, "functions.dump");
    dump[16] ^= 1;
    fs::write(path.join("functions.dump"), &dump).unwrap();
    assert!(rebuild_index(&path, VERSIONS, "functions").is_err());
    let options = LoadOptions {
        write_text_dump: true,
        text_dump_dir: Some(&output),
    };
    assert!(load(&path, VERSIONS, options).is_err());
    assert!(!output.exists());
    assert!(save(&path, &package, SaveOptions::default()).is_err());
}

#[test]
fn all_tables_round_trip_with_their_own_columns() {
    let area = tempfile::tempdir().unwrap();
    let path = area.path().join("package");
    let mut package = fixture();
    for (table, key, row) in [
        (
            "interfaces",
            INTERFACE,
            json!({"interface_hash": INTERFACE, "name": "f", "public_contract_hash": CONTRACT}),
        ),
        (
            "contracts",
            CONTRACT,
            json!({"contract_hash": CONTRACT, "contract_kind": "function",  "user_request_texts": ["request"], "review_records": [{"decision": "approved"}]}),
        ),
        (
            "contract_rules",
            &format!("{CONTRACT}:{RULE}"),
            json!({"contract_hash": CONTRACT, "rule_hash": RULE, "kind": "requires", "predicate": true}),
        ),
        (
            "contract_rules",
            &format!("{CONTRACT}:{CONTEXT}"),
            json!({"contract_hash": CONTRACT, "rule_hash": CONTEXT, "kind": "process_case",
                "predicate": {"id": "broken-pipe", "requirements": ["handles-failing-output"],
                    "args": [], "stdin": "", "stdout_sink": "broken_pipe",
                    "stdout": null, "exit": "nonzero"}}),
        ),
        (
            "bindings",
            &format!("{VERSION}:{INTERFACE}::"),
            json!({"version_hash": VERSION, "interface_hash": INTERFACE, "arch": "", "os": "", "impl_hash": FIRST}),
        ),
        (
            "bindings",
            &format!("{VERSION}:{INTERFACE}:x86_64:linux"),
            json!({"version_hash": VERSION, "interface_hash": INTERFACE, "arch": "x86_64", "os": "linux", "impl_hash": SECOND}),
        ),
        (
            "bindings",
            &format!("{VERSION}:{INTERFACE}::ios-simulator"),
            json!({"version_hash": VERSION, "interface_hash": INTERFACE, "arch": "", "os": "ios-simulator", "impl_hash": SECOND}),
        ),
        (
            "structures",
            STRUCTURE,
            json!({"struct_impl_hash": STRUCTURE, "type_hash": TYPE, "canonical_declaration": {"name": "fixture.S", "fields": [], "parents": [], "copy_policy": "copyable"}}),
        ),
        (
            "structure_types",
            TYPE,
            json!({"type_hash": TYPE, "identity_hash": IDENTITY, "aggregate_kind": "struct", "ordered_member_types": []}),
        ),
        (
            "structure_layouts",
            LAYOUT,
            json!({"layout_hash": LAYOUT, "type_hash": TYPE, "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1},
                "layout_descriptor": {"field_offsets": [], "size": 0, "alignment": 1,
                    "internal_padding": [], "trailing_padding": 0, "array_stride": 0}}),
        ),
        (
            "structure_bindings",
            &format!("{VERSION}:s"),
            json!({"version_hash": VERSION, "name": "s", "struct_impl_hash": STRUCTURE}),
        ),
        (
            "verification_obligations",
            OBLIGATION,
            json!({"obligation_hash": OBLIGATION, "kind": "body_conformance", "caller_impl_hash": FIRST, "verification_context_hash": CONTEXT}),
        ),
        (
            "verification_runs",
            "run",
            json!({"run_id": "run", "obligation_hash": OBLIGATION, "status": "proved", "toolchain_digest": TOOLCHAIN, "checked_at": "2026-11-26T00:00:00Z"}),
        ),
    ] {
        package
            .tables
            .get_mut(table)
            .unwrap()
            .insert(key.into(), row);
    }
    save(&path, &package, SaveOptions::default()).unwrap();
    assert_eq!(
        load(&path, VERSIONS, LoadOptions::default()).unwrap(),
        package
    );

    let wrong = area.path().join("wrong");
    let bindings = package.tables.get_mut("bindings").unwrap();
    let binding = bindings.remove(&format!("{VERSION}:{INTERFACE}::")).unwrap();
    bindings.insert("arbitrary-key".into(), binding);
    let error = save(&wrong, &package, SaveOptions::default()).unwrap_err();
    assert!(error
        .to_string()
        .contains("bindings: row key does not match"));
    assert!(!wrong.exists());
    let bindings = package.tables.get_mut("bindings").unwrap();
    let binding = bindings.remove("arbitrary-key").unwrap();
    bindings.insert(format!("{VERSION}:{INTERFACE}::"), binding);

    let mut invalid_binding = package.clone();
    let bindings = invalid_binding.tables.get_mut("bindings").unwrap();
    let mut row = bindings.remove(&format!("{VERSION}:{INTERFACE}::")).unwrap();
    row["arch"] = json!("armv7");
    row["os"] = json!("linux");
    bindings.insert(format!("{VERSION}:{INTERFACE}:armv7:linux"), row);
    let error = save(&wrong, &invalid_binding, SaveOptions::default()).unwrap_err();
    assert!(error
        .to_string()
        .contains("unregistered architecture or OS target"));
    assert!(!wrong.exists());

    let mut prefixed = package.clone();
    prefixed.tables.get_mut("versions").unwrap().get_mut(VERSION).unwrap()["binding_hash"] =
        json!(format!("sha256:{BINDING_DIGEST}"));
    let error = save(&wrong, &prefixed, SaveOptions::default()).unwrap_err();
    assert!(error.to_string().contains("versions: invalid binding_hash"));
    assert!(!wrong.exists());

    let version = package.tables["versions"][VERSION].clone();
    package
        .tables
        .get_mut("functions")
        .unwrap()
        .insert("wrong".into(), version);
    let error = save(&wrong, &package, SaveOptions::default()).unwrap_err();
    assert!(error.to_string().contains("functions: unknown column"));
    assert!(!wrong.exists());
}

#[test]
fn verification_certificates_round_trip_with_legacy_rows_without_a_writer_cutoff() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let area = tempfile::tempdir().unwrap();
    let mut package = fixture();
    let runs = package.tables.get_mut("verification_runs").unwrap();
    for (id, size) in [(FIRST, None), (SECOND, Some(9_999)), (IDENTITY, Some(10_000)), (LAYOUT, Some(10_001))] {
        let mut row = json!({"run_id": id, "obligation_hash": OBLIGATION, "status": "VERIFIED",
                             "toolchain_digest": TOOLCHAIN, "checked_at": "42"});
        if let Some(size) = size {
            let bytes = (0..size).map(|i| (i % 256) as u8).collect::<Vec<_>>();
            row["certificate"] = json!({"format":"third-party/v1", "payload":STANDARD.encode(bytes)});
        }
        runs.insert(id.into(), row);
    }
    let path = area.path().join("source");
    let reexport = area.path().join("reexport");
    let options = SaveOptions { write_text_dump: true };
    save(&path, &package, options).unwrap();
    let imported = load(&path, VERSIONS, LoadOptions::default()).unwrap();
    assert_eq!(imported, package);
    save(&reexport, &imported, options).unwrap();
    for name in ["verification_runs.dump", "verification_runs.index.json", "verification_runs.json"] {
        assert_eq!(read(&path, name), read(&reexport, name));
    }

    for certificate in [
        json!(null),
        json!({"format":"", "payload":"AA=="}),
        json!({"format":"non-ascii-é/v1", "payload":"AA=="}),
        json!({"format":"external/v1", "payload":"bad!"}),
        json!({"format":"external/v1"}),
        json!({"format":"external/v1", "payload":"AA==", "extra":0}),
    ] {
        let mut malformed = package.clone();
        malformed.tables.get_mut("verification_runs").unwrap().get_mut(FIRST).unwrap()
            ["certificate"] = certificate;
        assert!(save(&area.path().join("invalid"), &malformed, options).is_err());
    }
}

fn legacy_import_fixture() -> (Package, String) {
    let manifest = Manifest {
        language_version: CALLABLE_EFFECTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    };
    let mut package = Package::empty(manifest);
    let signature = parse_function_signature(&package.manifest, "unsafe (value: I32) -> I32").unwrap();
    let signature = package.stage_function_signature(&signature.typed).unwrap();
    let declaration = json!({
        "abi": "macos-aarch64-c", "symbol": "abs", "linkage": "system_library", "library": "System",
    });
    let row = json!({
        "impl_hash": FIRST, "function_signature_hash": signature, "provided_contract_hash": PROVIDED,
        "arch": "aarch64", "os": "macos", "c_import": declaration,
    });
    package.tables.get_mut("contracts").unwrap().insert(PROVIDED.into(), json!({
        "contract_hash": PROVIDED, "contract_kind": "function", "user_request_texts": [], "review_records": [],
    }));
    package.tables.get_mut("functions").unwrap().insert(FIRST.into(), row);
    (package, signature)
}

#[test]
fn preserves_legacy_imports_and_round_trips_v17_symbol_references() {
    let root = tempfile::tempdir().unwrap();
    let (mut package, signature) = legacy_import_fixture();
    let legacy = root.path().join("legacy");
    let editions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    save(&legacy, &package, SaveOptions::default()).unwrap();
    assert_eq!(load(&legacy, editions, LoadOptions::default()).unwrap(), package);

    let provider = CImportProvider {
        abi: MACOS_AARCH64_C_ABI.into(), linkage: CImportLinkage::SystemLibrary,
        archive_sha256: None, library: Some("System".into()),
    };
    let pin = package.stage_c_import(&provider).unwrap();
    assert_eq!(package.stage_c_import(&provider).unwrap(), pin);
    let function = package.tables.get_mut("functions").unwrap().get_mut(FIRST).unwrap();
    let fields = function.as_object_mut().unwrap();
    fields.remove("c_import");
    fields.insert("canonical_body".into(), json!({"foreign": {"import_hash": pin, "symbol": "abs"}}));
    let current = root.path().join("current");
    save(&current, &package, SaveOptions { write_text_dump: true }).unwrap();
    assert_eq!(load(&current, editions, LoadOptions::default()).unwrap(), package);

    let graph = load_graph(&current, editions, GraphLoadOptions::default()).unwrap();
    let (_, import) = graph.get("functions", &[FIRST]).unwrap().outgoing()
        .find(|(relation, _)| *relation == Relation::Import).unwrap();
    assert_eq!(import.object().storage_key, pin);
    assert!(graph.get("functions", &[FIRST]).unwrap().outgoing().any(|(relation, node)|
        relation == Relation::Signature && node.object().storage_key == signature));

    let parsed: serde_json::Value = serde_json::from_slice(&read(&current, "functions.json")).unwrap();
    assert_eq!(parsed[0]["canonicalBody"], json!({"foreign": {"importHash": pin, "symbol": "abs"}}));
    assert!(parsed[0].get("cImport").is_none());

    let legacy_graph = load_graph(&legacy, editions, GraphLoadOptions::default()).unwrap();
    let mut linked = package.clone();
    linked.manifest.dependencies.insert("legacy".into(), "1".into());
    let mixed = root.path().join("mixed");
    save(&mixed, &linked, SaveOptions::default()).unwrap();
    let graph = load_graph(&mixed, editions, GraphLoadOptions {
        dependencies: BTreeMap::from([(("legacy", "1"), &legacy_graph)]),
        ..GraphLoadOptions::default()
    }).unwrap();
    assert!(graph.get("functions", &[FIRST]).unwrap().outgoing()
        .any(|(relation, _)| relation == Relation::Import));

    let current_graph = load_graph(&current, editions, GraphLoadOptions::default()).unwrap();
    let current_hash = current_graph.get("functions", &[FIRST]).unwrap().object().content_hash.clone();
    let mut consumer = Package::empty(package.manifest.clone());
    consumer.manifest.dependencies = BTreeMap::from([
        ("first".into(), "1".into()),
        ("second".into(), "1".into()),
    ]);
    let consumer_path = root.path().join("consumer");
    save(&consumer_path, &consumer, SaveOptions::default()).unwrap();
    for (first, second) in [(&legacy_graph, &current_graph), (&current_graph, &legacy_graph)] {
        let graph = load_graph(&consumer_path, editions, GraphLoadOptions {
            dependencies: BTreeMap::from([(("first", "1"), first), (("second", "1"), second)]),
            ..GraphLoadOptions::default()
        }).unwrap();
        let function = graph.by_content_hash("functions", &current_hash).unwrap();
        assert_eq!(function.object().storage_key, FIRST);
        assert!(function.outgoing().any(|(relation, node)|
            relation == Relation::Import && node.object().storage_key == pin));
    }

    let mut ambiguous = package.clone();
    ambiguous.tables.get_mut("functions").unwrap().get_mut(FIRST).unwrap()
        ["canonical_body"]["source"] = json!("{ 1 }");
    assert!(save(&root.path().join("two-variants"), &ambiguous, SaveOptions::default())
        .unwrap_err().to_string().contains("select one implementation"));

    package.tables.get_mut("imports").unwrap().remove(&pin);
    assert!(Graph::from_package(&package).is_err());
}

#[test]
fn foreign_functions_resolve_signatures_from_dependencies() {
    let root = tempfile::tempdir().unwrap();
    let (mut legacy, signature) = legacy_import_fixture();
    let mut dependency = Package::empty(legacy.manifest.clone());
    let signature_row = legacy.tables.get_mut("function_signatures").unwrap().remove(&signature).unwrap();
    dependency.tables.get_mut("function_signatures").unwrap().insert(signature.clone(), signature_row);
    let dependency_graph = Graph::from_package(&dependency).unwrap();
    legacy.manifest.dependencies.insert("dependency".into(), "1".into());

    let mut current = legacy.clone();
    let pin = current.stage_c_import(&CImportProvider {
        abi: MACOS_AARCH64_C_ABI.into(), linkage: CImportLinkage::SystemLibrary,
        archive_sha256: None, library: Some("System".into()),
    }).unwrap();
    let fields = current.tables.get_mut("functions").unwrap().get_mut(FIRST).unwrap().as_object_mut().unwrap();
    fields.remove("c_import");
    fields.insert("canonical_body".into(), json!({"foreign": {"import_hash": pin, "symbol": "abs"}}));

    let editions = &[CALLABLE_EFFECTS_LANGUAGE_VERSION];
    for (name, package) in [("legacy", legacy), ("current", current)] {
        let path = root.path().join(name);
        save(&path, &package, SaveOptions::default()).unwrap();
        assert_eq!(load(&path, editions, LoadOptions::default()).unwrap(), package);
        let graph = load_graph(&path, editions, GraphLoadOptions {
            dependencies: BTreeMap::from([(("dependency", "1"), &dependency_graph)]),
            ..GraphLoadOptions::default()
        }).unwrap();
        assert!(graph.get("functions", &[FIRST]).unwrap().outgoing().any(|(relation, node)|
            relation == Relation::Signature && node.object().storage_key == signature));
    }
}
