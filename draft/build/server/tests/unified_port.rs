use llmlang_server::{Server, StateStore};
use serde_json::json;

#[test]
fn sqlite_cannot_open_or_create_a_state_directory() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("disabled");
    let error = Server::open_with_store(&root, StateStore::Sqlite)
        .err()
        .expect("SQLite must be unavailable");
    assert_eq!(error.code, "UnsupportedStateStore");
    assert!(!root.exists());
}

#[test]
fn invalid_package_entry_does_not_block_the_catalog() {
    let directory = tempfile::tempdir().unwrap();
    let packages = directory.path().join("packages");
    let bad = packages.join("Bad package");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("package.pb"), b"not protobuf").unwrap();
    let mut server = Server::open_with_packages_dir(
        &directory.path().join("state"), StateStore::Memory, &packages,
    ).unwrap();
    assert_eq!(server.call("inspect_spg", json!({})).unwrap()["packages"], json!([]));
    let error = server.call("open_workspace", json!({"package_name":"Bad package"})).unwrap_err();
    assert!(error.message.contains("Bad package"));
    assert!(server.call("create_package", json!({"name":"Another package"})).is_ok());
}

#[test]
fn current_unified_workspace_is_the_only_supported_profile() {
    let parent = tempfile::tempdir().unwrap();
    let mut server = Server::open(&parent.path().join("memory")).unwrap();
    let workspace = server.call("create_package", json!({"name": "Example package"})).unwrap();
    let id = &workspace["workspace_id"];
    assert_eq!(workspace["package_name"], "Example package");
    assert_eq!(workspace["revision"], 0);
    assert_eq!(server.call("inspect_workspace", json!({"workspace_id": id})).unwrap(), workspace);

    let changes = json!({"workspace_id":id,"expected_revision":0,"idempotency_key":"first",
        "operations":[{"op":"put_contract","id":"plain","rules":[]},
            {"op":"put_function","id":"value","signature":"() -> I32",
             "canonical_body":"{ return 1i32; }","provided_contract":{"local":"plain"}}]});
    let edited = server.call("apply_change_set", changes.clone()).unwrap();
    assert_eq!(edited["revision"], 1);
    assert_eq!(server.call("apply_change_set", changes).unwrap(), edited);

    let legacy_package = parent.path().join("legacy");
    std::fs::create_dir(&legacy_package).unwrap();
    std::fs::write(legacy_package.join("package.json"), "{}").unwrap();
    for (tool, input) in [
        ("create_package", json!({"name":"legacy","unified":false})),
        ("create_package", json!({"name":"legacy","language_version":"0"})),
        ("create_package", json!({"name":"../outside"})),
        ("import_package", json!({"path":legacy_package})),
        ("open_workspace", json!({"snapshot_id":"historical"})),
        ("build_package", json!({"package_name":"Example package","target":"linux-x86_64",
            "expected_version_hash":"obsolete argument"})),
        ("boolean_session", json!({"action":"capabilities"})),
        ("discover_target_profile", json!({})),
    ] {
        assert!(server.call(tool, input).is_err(), "{tool} should be unavailable for this request");
    }
}

#[test]
fn package_names_require_printable_ascii() {
    let directory = tempfile::tempdir().unwrap();
    let packages = directory.path().join("packages");
    let unicode_package = packages.join("пакет");
    std::fs::create_dir_all(&unicode_package).unwrap();
    let metadata = llmlang_spg::encode_object(&json!({"name":"пакет","selection":{"version":null,"entry_point":null}})).unwrap();
    std::fs::write(unicode_package.join("package.pb"), metadata).unwrap();
    let mut server = Server::open_with_packages_dir(
        &directory.path().join("state"), StateStore::Memory, &packages,
    ).unwrap();
    assert_eq!(server.call("inspect_spg", json!({})).unwrap()["packages"], json!([]));

    let workspace = server.call("create_package", json!({"name":"ASCII package-1.0"})).unwrap();
    for (tool, input) in [
        ("create_package", json!({"name":"пакет"})),
        ("create_package", json!({"name":"bad\nname"})),
        ("open_workspace", json!({"package_name":"пакет"})),
        ("inspect_spg", json!({"package_name":"пакет"})),
        ("build_package", json!({"package_name":"пакет","target":"linux-x86_64"})),
        ("find_functions_by_parameter_types", json!({"scope":{"package_name":"пакет"},"parameters":[]})),
        ("import_package", json!({"path":unicode_package})),
        ("apply_change_set", json!({"workspace_id":workspace["workspace_id"],"expected_revision":0,
            "idempotency_key":"invalid-import",
            "operations":[{"op":"put_import","library":"пакет","type":"native_package"}]})),
    ] {
        let error = server.call(tool, input).unwrap_err();
        assert!(error.message.contains("printable ASCII"), "{tool}: {error}");
    }
}

#[test]
fn function_contracts_are_authored_the_same_way_on_linux_and_macos() {
    let directory = tempfile::tempdir().unwrap();
    let mut server = Server::open(&directory.path().join("memory")).unwrap();
    let workspace = server.call("create_package", json!({"name": "contract_targets"})).unwrap();
    let workspace_id = &workspace["workspace_id"];
    let authored = server.call("apply_change_set", json!({
        "workspace_id": workspace_id,
        "expected_revision": 0,
        "idempotency_key": "both-targets",
        "operations": [
            {"op": "put_contract", "id": "seven",
             "rules": [{"kind": "ensures", "predicate": "result == 7"}]},
            {"op": "put_function", "id": "linux", "signature": "() -> I32",
             "arch": "x86_64", "os": "linux",
             "canonical_body": "{ return 7i32; }", "provided_contract": {"local": "seven"}},
            {"op": "put_function", "id": "macos", "signature": "() -> I32",
             "arch": "aarch64", "os": "macos",
             "canonical_body": "{ return 7i32; }", "provided_contract": {"local": "seven"}}
        ]
    })).unwrap();
    assert_eq!(authored["revision"], 1);
    assert!(authored["identities"]["linux"].is_string());
    assert!(authored["identities"]["macos"].is_string());
    assert_ne!(authored["identities"]["linux"], authored["identities"]["macos"]);
}

#[test]
fn foreign_functions_are_declared_by_package_imports() {
    let directory = tempfile::tempdir().unwrap();
    let mut server = Server::open(&directory.path().join("memory")).unwrap();
    let workspace = server.call("create_package", json!({"name": "external_math"})).unwrap();
    let workspace_id = &workspace["workspace_id"];
    let authored = server.call("apply_change_set", json!({
        "workspace_id": workspace_id,
        "expected_revision": 0,
        "idempotency_key": "declare-foreign-symbol",
        "operations": [
            {"op": "put_import", "library": "math_provider", "type": "static_library_only"},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "vendor_call", "signature": "(number: I32) -> I32",
             "arch": "x86_64", "os": "linux",
             "canonical_body": {"foreign": {"library": "math_provider", "type": "static_library_only",
                                           "symbol": "increment_number", "callingConvention": "C"}},
             "provided_contract": {"local": "plain"}}
        ]
    })).unwrap();
    assert_eq!(authored["revision"], 1);
    assert!(authored["identities"]["vendor_call"].is_string());
}

#[test]
fn resource_effect_declarations_remain_inspectable_but_cannot_be_published() {
    let directory = tempfile::tempdir().unwrap();
    let mut server = Server::open(&directory.path().join("memory")).unwrap();
    let workspace = server.call("create_package", json!({"name": "native_resource_test"})).unwrap();
    let id = &workspace["workspace_id"];
    let authored = server.call("apply_change_set", json!({
        "workspace_id": id,
        "expected_revision": 0,
        "idempotency_key": "native-effect",
        "operations": [
            {"op": "put_import", "library": "System", "type": "shared_library_only"},
            {"op": "put_contract", "id": "released",
             "rules": [{"kind": "foreign_effect", "predicate": "close_descriptor"}]},
            {"op": "put_function", "id": "release", "signature": "unsafe (fd: I32) -> I32",
             "arch": "aarch64", "os": "macos",
             "canonical_body": {"foreign": {"library": "System", "type": "shared_library_only",
                                           "symbol": "close", "callingConvention": "C"}},
             "provided_contract": {"local": "released"}},
            {"op": "put_interface", "id": "api", "name": "native_resource_test.release",
             "signature": "unsafe (fd: I32) -> I32", "public_contract": {"local": "released"}},
            {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "release"},
             "arch": "aarch64", "os": "macos", "expected_implementation": null}
        ]
    })).unwrap();
    let selection = json!({"workspace_id": id, "expected_revision": authored["revision"]});
    for tool in ["verify_workspace", "commit_workspace"] {
        let error = server.call(tool, selection.clone()).unwrap_err();
        assert_eq!(error.code, "UnsupportedProfile", "{tool}: {error}");
        assert!(error.message.contains("native resource effects"), "{error}");
    }
    let workspace = server.call("inspect_workspace", json!({"workspace_id": id})).unwrap();
    assert_eq!(workspace["revision"], authored["revision"]);
    assert_eq!(server.call("inspect_spg", json!({})).unwrap()["packages"], json!([]));
}
