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
        if table == "exports" {
            assert!(!binary.join("exports.dump").exists());
            assert!(!with_text.join("exports.json").exists());
            continue;
        }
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
    let old_manifest = String::from_utf8(manifest.clone())
        .unwrap()
        .replace("llmlang.spg.tables.v11", "llmlang.spg.tables.v10");
    fs::write(path.join("manifest.json"), old_manifest).unwrap();
    let error = load(&path, VERSIONS, LoadOptions::default()).unwrap_err();
    assert!(error.to_string().contains("unsupported repository profile"));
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
            json!({"struct_impl_hash": STRUCTURE, "type_hash": TYPE, "canonical_declaration": {}}),
        ),
        (
            "structure_types",
            TYPE,
            json!({"type_hash": TYPE, "identity_hash": IDENTITY, "aggregate_kind": "struct", "ordered_member_types": [], "representation_requirements": {}}),
        ),
        (
            "structure_layouts",
            LAYOUT,
            json!({"layout_hash": LAYOUT, "type_hash": TYPE, "target_abi_profile": {}, "layout_descriptor": {}}),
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
            json!({"run_id": "run", "obligation_hash": OBLIGATION, "status": "proved", "toolchain_digest": TOOLCHAIN, "evidence_ref": "evidence", "checked_at": "2026-11-26T00:00:00Z"}),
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
