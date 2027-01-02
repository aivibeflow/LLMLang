use llmlang_server::{Server, StateStore};
use serde_json::json;

#[test]
fn unified_scalar_array_length_uses_the_reserved_builtin() {
    let parent = tempfile::tempdir().unwrap();
    let mut server = Server::open(&parent.path().join("memory")).unwrap();
    let workspace = server.call("create_package", json!({"name": "array_length"})).unwrap();
    let change = |callee: &str| json!({
        "workspace_id": workspace["workspace_id"], "expected_revision": 0,
        "idempotency_key": callee,
        "operations": [
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "length", "signature": "() -> USize",
             "canonical_body": format!("{{ let a = [1u8, 2u8]; return {callee}(a); }}"),
             "provided_contract": {"local": "plain"}}
        ]
    });
    let error = server.call("apply_change_set", change("slice::len")).unwrap_err();
    assert!(error.message.contains("retained package requirements"), "{error}");
    let edited = server.call("apply_change_set", change("builtin__len")).unwrap();
    assert_eq!(edited["revision"], 1);
    assert!(edited["identities"]["length"].is_string());
}

#[test]
fn unified_narrow_u8_uses_a_mandatory_range_check() {
    let parent = tempfile::tempdir().unwrap();
    let mut server = Server::open(&parent.path().join("memory")).unwrap();
    let workspace = server.call("create_package", json!({"name": "narrow_checked"})).unwrap();
    let change = |arguments: &str| json!({
        "workspace_id": workspace["workspace_id"], "expected_revision": 0,
        "idempotency_key": format!("narrow({arguments})"),
        "operations": [
            {"op": "put_contract", "id": "checked", "rules": [
                {"kind": "error_declaration", "error_label": "ArithmeticOverflow"}
            ]},
            {"op": "put_function", "id": "narrow", "signature": "(x: I64) -> U8",
             "canonical_body": format!("{{ let val: U8 = narrow_u8({arguments}); return val; }}"),
             "provided_contract": {"local": "checked"}}
        ]
    });
    for arguments in ["", "x, runtime", "x, disable"] {
        let error = server.call("apply_change_set", change(arguments)).unwrap_err();
        assert!(error.message.contains("expected narrow_u8(value)"), "{error}");
    }
    let edited = server.call("apply_change_set", change("x")).unwrap();
    assert_eq!(edited["revision"], 1);
    assert!(edited["identities"]["narrow"].is_string());
}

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

#[cfg(all(target_os = "linux", target_arch = "x86_64", target_env = "gnu"))]
#[test]
fn shared_import_uses_platform_loader_for_its_dependencies() {
    use sha2::{Digest, Sha256};
    use std::{fs, path::Path, process::Command};

    let fixtures = tempfile::tempdir().unwrap();
    let state = fixtures.path().join("state");
    let mut server = Server::open(&state).unwrap();
    let providers = state.join("native-libraries/linux-x86_64");
    fs::create_dir_all(&providers).unwrap();
    let library = "llmlang_dynamic_fixture";
    let symbol = "llmlang_dynamic_multiply";
    let source = fixtures.path().join("shared.c");
    let so = providers.join(format!("lib{library}.so"));
    let compile = |definition: &str, link_args: &[&str]| {
        fs::write(&source, definition).unwrap();
        let status = Command::new("cc").args(["-shared", "-fPIC"])
            .arg(&source).args(link_args).arg("-o").arg(&so).status().unwrap();
        assert!(status.success());
    };
    let name = "dynamic_fixture";
    let signature = "(value: I32) -> I32";
    let policy = "shared_library_first";
    let workspace = server.call("create_package", json!({"name": name})).unwrap();
    let id = &workspace["workspace_id"];
    let edited = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": 0, "idempotency_key": "dynamic-import", "operations": [
            {"op": "put_import", "library": library, "type": policy},
            {"op": "set_version", "version": "1", "expected_version": null},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "foreign", "signature": signature, "arch": "x86_64", "os": "linux",
             "canonical_body": {"foreign": {"library": library, "type": policy, "symbol": symbol,
                                           "callingConvention": "C"}},
             "provided_contract": {"local": "plain"}},
            {"op": "put_interface", "id": "api", "name": "dynamic_fixture.foreign", "signature": signature,
             "public_contract": {"local": "plain"}},
            {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "foreign"},
             "expected_implementation": null, "arch": "x86_64", "os": "linux"},
            {"op": "put_export", "interface": {"local": "api"},
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_multiply"}}
        ]
    })).unwrap();
    server.call("commit_workspace", json!({"workspace_id": id, "expected_revision": edited["revision"]})).unwrap();
    let args = json!({"package_name": name, "target": "linux-x86_64", "artifact_kind": "c_shared"});
    let object = fixtures.path().join("archive.o");
    fs::write(&source, "int llmlang_dynamic_multiply(int x) { return -1; }").unwrap();
    assert!(Command::new("cc").arg("-c").arg(&source).arg("-o").arg(&object).status().unwrap().success());
    let archive = providers.join(format!("lib{library}.a"));
    assert!(Command::new("ar").arg("rcs").arg(&archive).arg(&object).status().unwrap().success());
    fs::copy(&archive, &so).unwrap();
    let error = server.call("build_package", args.clone()).unwrap_err();
    assert!(error.message.contains("conflicting native artifact identity"), "{error}");
    for bad in ["int other(int x) { return x; }", "int llmlang_dynamic_multiply = 7;"] {
        compile(bad, &[]);
        let error = server.call("build_package", args.clone()).unwrap_err();
        assert_eq!(error.code, "BuildFailed");
        assert!(error.message.contains("does not define function"), "{error}");
    }
    let dependencies = fixtures.path().join("dependencies");
    fs::create_dir(&dependencies).unwrap();
    let helper = dependencies.join("libverilang_loader_helper.so");
    fs::write(&source, "int loader_helper(int x) { return 7 * x; }").unwrap();
    assert!(Command::new("cc")
        .args(["-shared", "-fPIC", "-Wl,-soname,libverilang_loader_helper.so"])
        .arg(&source).arg("-o").arg(&helper).status().unwrap().success());
    compile(
        "#include <errno.h>\n__attribute__((constructor)) static void init(void) { errno = 99; }\n\
         extern int loader_helper(int);\n\
         int llmlang_dynamic_multiply(int x) { return loader_helper(x); }",
        &["-L", dependencies.to_str().unwrap(), "-lverilang_loader_helper"],
    );
    let digest = |path: &Path| format!("{:x}", Sha256::digest(fs::read(path).unwrap()));
    let expected = digest(&so);
    let built = server.call("build_package", args).unwrap();
    let selected = &built["native_resolutions"][0];
    assert_eq!(selected["linkage"], "shared");
    assert_eq!(selected["identity"], expected);
    assert_eq!(built["native_providers"].as_array().unwrap().len(), 1);
    let provider = &built["native_providers"][0];
    assert_eq!(provider["soname"], format!("libllmlang_native_{expected}.so"));
    let copy = Path::new(provider["artifact"].as_str().unwrap());
    assert_eq!(digest(copy), expected);
    fs::remove_file(so).unwrap();
    // The direct provider travels with the consumer. The platform loader
    // searches for the provider's dependency using its ordinary policy.
    let relocated = fixtures.path().join("relocated");
    fs::create_dir(&relocated).unwrap();
    let library = relocated.join("libclient.so");
    fs::copy(built["artifact"].as_str().unwrap(), &library).unwrap();
    fs::copy(copy, relocated.join(copy.file_name().unwrap())).unwrap();
    let client = relocated.join("client");
    fs::write(&source, "#include <errno.h>\nextern int llmlang_c_multiply(int);\n\
        int main(void) { errno = 17; return llmlang_c_multiply(6) != 42 || errno != 17 \
            || llmlang_c_multiply(3) != 21 || errno != 17; }").unwrap();
    assert!(Command::new("cc").arg(&source).arg(&library)
        .arg("-o").arg(&client).status().unwrap().success());
    let run = Command::new(&client)
        .current_dir(fixtures.path())
        .env("LD_LIBRARY_PATH", &dependencies)
        .output().unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
}
