use super::*;
use super::tests::private_state_directory;

const CATALOG: &str = "layout_archive";
const NETWORK: &str = "layout_network";
const HOST: &str = "layout_host";
const CONSUMER: &str = "layout_consumer";
const MISSING_PIN: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

fn publish(server: &mut Server, name: &str, mut operations: Vec<Value>) -> (Value, Value) {
    let workspace = server.call("create_package", json!({
        "name": name, "language_version": llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION,
    })).unwrap();
    let mut setup = vec![
        json!({"op": "set_version", "version": "1", "expected_version": null}),
        json!({"op": "put_contract", "id": "plain", "rules": []}),
    ];
    setup.append(&mut operations);
    let authored = server.call("apply_change_set", json!({
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
        "idempotency_key": "fixture", "operations": setup,
    })).unwrap();
    let scope = json!({"workspace_id": workspace["workspace_id"], "expected_revision": authored["revision"]});
    let verified = server.call("verify_workspace", scope.clone()).unwrap();
    assert_eq!(verified["report"]["ok"], true, "{verified}");
    (server.call("commit_workspace", scope).unwrap(), authored["identities"].clone())
}

fn pin_dependency(name: &str) -> Value {
    json!({"op": "pin_dependency", "name": name, "version": "1", "expected_version": null})
}

fn exported(owner: &str, name: &str, signature: &str, body: &str) -> [Value; 4] {
    let interface = format!("{name}_api");
    [
        json!({"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
               "provided_contract": {"local": "plain"}, "arch": "x86_64", "os": "linux"}),
        json!({"op": "put_interface", "id": interface, "name": format!("{owner}.{name}"),
               "public_contract": {"local": "plain"}}),
        json!({"op": "bind", "interface": {"local": interface}, "implementation": {"local": name},
               "expected_implementation": null, "arch": "x86_64", "os": "linux"}),
        json!({"op": "put_export", "interface": {"local": interface},
               "declaration": {"abi": llmlang_spg::LINUX_X86_64_C_ABI, "symbol": format!("llmlang_c_{owner}_{name}")}}),
    ]
}

fn replace_function(program: &mut Program, implementation: &str, source: Value, signature: Value) {
    let mut package = program.package();
    let mut row = package.tables.get_mut("functions").unwrap().remove(implementation).unwrap();
    let contract = row["provided_contract_hash"].as_str().unwrap();
    let identity = changes::function_identity(&signature, &source, contract, native::LINUX_X86_64).unwrap();
    row["function_signature_hash"] = json!(package.stage_function_signature(&signature).unwrap());
    row["impl_hash"] = json!(identity);
    row["canonical_body"] = source;
    package.tables.get_mut("functions").unwrap().insert(identity.clone(), row);
    for binding in package.tables.get_mut("bindings").unwrap().values_mut() {
        if binding["impl_hash"] == implementation {
            binding["impl_hash"] = json!(identity);
        }
    }
    let version = changes::version_identity("1").unwrap();
    let binding = changes::binding_identity(&package, &version).unwrap();
    package.tables.get_mut("versions").unwrap().get_mut(&version).unwrap()["binding_hash"] = json!(binding);
    for table in ["verification_obligations", "verification_runs"] {
        package.tables.get_mut(table).unwrap().clear();
    }
    program.tables = package.tables;
}

fn signature(program: &Program, implementation: &str) -> Value {
    program.package().function_signature(&program.tables["functions"][implementation]).unwrap().typed
}

fn direct_call(ids: &Value, name: &str) -> String {
    format!("{{ call({}, {}) }}", ids[name], ids["plain"])
}

fn archive_bytes(path: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fs::read_dir(path).unwrap().map(|entry| {
        let entry = entry.unwrap();
        (PathBuf::from(entry.file_name()), fs::read(entry.path()).unwrap())
    }).collect()
}

fn import_dependencies(server: &mut Server, packages: &[Value]) {
    for committed in packages {
        let path = Path::new(committed["package_path"].as_str().unwrap());
        let before = archive_bytes(path);
        let imported = server.call("import_package", json!({"path": path})).unwrap();
        assert_eq!(imported["snapshot_id"], committed["snapshot_id"]);
        assert_eq!(archive_bytes(path), before);
    }
}

#[test]
fn exact_import_rejects_binding_to_dependency_private_observer() {
    let source = private_state_directory();
    let mut author = Server::open(source.path()).unwrap();
    let owner = "private_state_owner";
    let consumer = "state_consumer";
    let account = format!("{owner}.Account");
    let target = json!({"abi": llmlang_spg::LINUX_X86_64_C_ABI, "version": 1});
    let (dependency, dependency_ids) = publish(&mut author, owner, vec![
        json!({"op": "put_state_contract", "id": "state", "kind": "structure",
            "state_signature": {"roles": [{"name": "self", "shape": {"fields": [{"path": ["balance"], "type": "I64"}]}}]},
            "rules": [{"kind": "invariant", "check_boundary": "operation_exit", "predicate": {
                "op": "binary", "operator": "ge",
                "left": {"op": "field", "role": "self", "state": "current", "path": ["balance"]},
                "right": {"op": "int", "value": 0},
            }}]}),
        json!({"op": "put_structure", "id": "account", "name": account, "parents": [],
            "copy_policy": "copyable", "contract_hash": {"local": "state"},
            "fields": [{"name": "balance", "type": "I64"}]}),
        json!({"op": "put_structure_layout", "id": "layout", "structure": {"local": "account"},
            "target_abi_profile": target, "fields": []}),
        json!({"op": "put_structure_type", "id": "ty", "layout": {"local": "layout"}}),
        json!({"op": "bind_structure_type", "name": account, "target_abi_profile": target,
            "chosen_type": {"local": "ty"}, "expected_type": null}),
        json!({"op": "put_function", "id": "observer", "signature": format!("(value: Structure<{account}>) -> I64"),
            "canonical_body": "{ value.balance }", "provided_contract": {"local": "plain"},
            "arch": "x86_64", "os": "linux"}),
    ]);
    let mut operations = vec![pin_dependency(owner)];
    operations.extend(exported(consumer, "read", "() -> I64", "{ 0i64 }"));
    operations.extend(exported(consumer, "make", &format!("() -> Structure<{account}>"),
        &format!("{{ record::{owner}::Account {{ balance: 42i64 }} }}")));
    let (control, ids) = publish(&mut author, consumer, operations);
    let mut archive = author.state.snapshots[control["snapshot_id"].as_str().unwrap()].clone();
    let public_binding = archive.tables.get_mut("bindings").unwrap().values_mut()
        .find(|row| row["impl_hash"] == ids["read"]).unwrap();
    public_binding["impl_hash"] = dependency_ids["observer"].clone();
    let version = changes::version_identity("1").unwrap();
    let binding = changes::binding_identity(&archive.package(), &version).unwrap();
    archive.tables.get_mut("versions").unwrap().get_mut(&version).unwrap()["binding_hash"] = json!(binding);
    for table in ["verification_obligations", "verification_runs"] {
        archive.tables.get_mut(table).unwrap().clear();
    }
    let path = source.path().join("private-observer-binding");
    llmlang_spg::save(&path, &archive.package(), SaveOptions::default()).unwrap();
    let loaded = llmlang_spg::load(&path, VERSIONS, LoadOptions::default()).unwrap();
    assert_eq!(loaded.tables, archive.tables);
    let id = snapshot_id(&archive).unwrap();
    write_atomic(&path.join("package.json"), &PackageMetadata {
        name: archive.name, selection: archive.selection, snapshot_id: id.clone(),
    }).unwrap();
    let before = archive_bytes(&path);

    let fresh = private_state_directory();
    let mut reader = Server::open(fresh.path()).unwrap();
    import_dependencies(&mut reader, &[dependency]);
    let refusal = reader.call("import_package", json!({"path": path})).unwrap_err();
    assert_eq!(refusal.code, "ValidationFailed", "{refusal}");
    assert!(refusal.message.contains("exact-layout function bindings require a local implementation"), "{refusal}");
    assert!(!reader.state.snapshots.contains_key(&id));
    assert_eq!(archive_bytes(&path), before);
    import_dependencies(&mut reader, &[control]);
}

/// The exact-layout profile's type and layout queries are content-addressed:
/// the merged-graph admission re-derives every provider structure declaration,
/// layout and type row before a body pin (`Record_<type_hash>`) resolves
/// against it, and merged rows only come from the candidate or an authorized
/// snapshot with conflict rejection. This is the ownership property of the
/// query attribution: a provider layout row tampered in the reader state fails
/// the consumer workspace with an identity mismatch, while the untampered
/// snapshot admits the same workspace.
#[test]
fn exact_layout_query_attribution_re_derives_provider_content() {
    let source = private_state_directory();
    let mut author = Server::open(source.path()).unwrap();
    let target = json!({"abi": llmlang_spg::LINUX_X86_64_C_ABI, "version": 1});
    let (catalog, types) = publish(&mut author, CATALOG, vec![
        json!({"op": "put_structure", "id": "header", "name": format!("{CATALOG}.Header"), "parents": [],
               "copy_policy": "copyable", "fields": [{"name": "port", "type": "U16"}]}),
        json!({"op": "put_structure_layout", "id": "net", "structure": {"local": "header"},
               "target_abi_profile": target, "fields": [{"name": "port", "options": [{"byte_order": "net"}]}]}),
        json!({"op": "put_structure_type", "id": "wire_type", "layout": {"local": "net"}}),
        json!({"op": "bind_structure_type", "name": format!("{CATALOG}.Header"), "target_abi_profile": target,
               "chosen_type": {"local": "wire_type"}, "expected_type": null}),
    ]);
    let pin = types["wire_type"].as_str().unwrap();
    let body = format!("{{ let header = Record_{pin} {{ port: 4660u16 }}; header.port }}");
    let mut operations = vec![pin_dependency(CATALOG)];
    operations.extend(exported(NETWORK, "read", "() -> U16", &body));
    let (network, _) = publish(&mut author, NETWORK, operations);

    let fresh = private_state_directory();
    let mut reader = Server::open(fresh.path()).unwrap();
    let snapshot_id = network["snapshot_id"].as_str().unwrap().to_owned();
    import_dependencies(&mut reader, &[catalog, network]);
    let workspace = reader.call("open_workspace", json!({"snapshot_id": snapshot_id})).unwrap();
    let scope = json!({"workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"]});
    let verified = reader.call("verify_workspace", scope.clone()).unwrap();
    assert_eq!(verified["report"]["ok"], true, "{verified}");

    // Tampering one provider layout row in the reader state breaks the content
    // identity the query attribution relies on: re-validation of the same
    // workspace must fail closed before any body pin resolves.
    let layout_hash = types["net"].as_str().unwrap();
    let catalog_id = reader.state.snapshots.iter()
        .find(|(_, program)| program.name == CATALOG)
        .map(|(id, _)| id.clone())
        .expect("imported catalog snapshot");
    let mut corrupted = reader.state.snapshots[&catalog_id].clone();
    corrupted.tables.get_mut("structure_layouts").unwrap().get_mut(layout_hash).unwrap()
        ["layout_descriptor"]["size"] = json!(4);
    reader.state.snapshots.insert(catalog_id, corrupted);
    let refusal = reader.call("verify_workspace", scope).unwrap_err();
    assert!(refusal.message.contains("exact structure layout identity or geometry mismatch"), "{refusal}");
    assert!(refusal.message.contains(layout_hash), "{refusal}");
}

#[test]
fn exact_import_rechecks_rebuilt_source_and_transitive_layout_pins() {
    let source = private_state_directory();
    let mut author = Server::open(source.path()).unwrap();
    let target = json!({"abi": llmlang_spg::LINUX_X86_64_C_ABI, "version": 1});
    let (catalog, types) = publish(&mut author, CATALOG, vec![
        json!({"op": "put_structure", "id": "header", "name": format!("{CATALOG}.Header"), "parents": [],
               "copy_policy": "copyable", "fields": [{"name": "port", "type": "U16"}]}),
        json!({"op": "put_structure_layout", "id": "net", "structure": {"local": "header"},
               "target_abi_profile": target, "fields": [{"name": "port", "options": [{"byte_order": "net"}]}]}),
        json!({"op": "put_structure_layout", "id": "host", "structure": {"local": "header"},
               "target_abi_profile": target, "fields": []}),
        json!({"op": "put_structure_type", "id": "wire_type", "layout": {"local": "net"}}),
        json!({"op": "put_structure_type", "id": "host_type", "layout": {"local": "host"}}),
        json!({"op": "bind_structure_type", "name": format!("{CATALOG}.Header"), "target_abi_profile": target,
               "chosen_type": {"local": "wire_type"}, "expected_type": null}),
    ]);
    let provider = |author: &mut Server, name, type_name, port| {
        let pin = types[type_name].as_str().unwrap();
        let body = format!("{{ let header = Record_{pin} {{ port: {port}u16 }}; header.port }}");
        let mut operations = vec![pin_dependency(CATALOG)];
        operations.extend(exported(name, "read", "() -> U16", &body));
        publish(author, name, operations)
    };
    let (network, network_ids) = provider(&mut author, NETWORK, "wire_type", 4660);
    let (host, host_ids) = provider(&mut author, HOST, "host_type", 22136);
    let mut operations = vec![pin_dependency(CATALOG), pin_dependency(NETWORK), pin_dependency(HOST)];
    operations.extend(exported(CONSUMER, "read_wire", "() -> U16", &direct_call(&network_ids, "read")));
    operations.extend(exported(CONSUMER, "make_wire", &format!("() -> Structure<{CATALOG}.Header>"),
        &format!("{{ record::{CATALOG}::Header {{ port: 42u16 }} }}")));
    let (control, ids) = publish(&mut author, CONSUMER, operations);
    let original = &author.state.snapshots[control["snapshot_id"].as_str().unwrap()];
    let make = ids["make_wire"].as_str().unwrap();
    let read = ids["read_wire"].as_str().unwrap();
    let dependencies = [catalog, network, host];

    let fresh = private_state_directory();
    let mut reader = Server::open(fresh.path()).unwrap();
    import_dependencies(&mut reader, &dependencies);
    import_dependencies(&mut reader, std::slice::from_ref(&control));
    let control_path = Path::new(control["package_path"].as_str().unwrap());
    let before = archive_bytes(control_path);
    let artifact = reader.call("build_package", json!({
        "snapshot_id": control["snapshot_id"], "target": "linux-x86_64", "artifact_kind": "c_shared",
    })).unwrap();
    assert!(Path::new(artifact["artifact"].as_str().unwrap()).is_file());
    assert_eq!(archive_bytes(control_path), before);

    let mut unknown_body = original.clone();
    replace_function(&mut unknown_body, make, json!(format!("{{ Record_{MISSING_PIN} {{ port: 42u16 }} }}")),
        signature(original, make));
    let mut wrong_signature = original.clone();
    let mut wrong_result = signature(original, make);
    wrong_result["result"]["type_hash"] = types["host_type"].clone();
    replace_function(&mut wrong_signature, make, original.tables["functions"][make]["canonical_body"].clone(),
        wrong_result);
    let mut unknown_call = original.clone();
    replace_function(&mut unknown_call, read, json!(format!("{{ call(\"{MISSING_PIN}\", {}) }}", ids["plain"])),
        signature(original, read));
    let mut layout_conflict = original.clone();
    replace_function(&mut layout_conflict, read, json!(direct_call(&host_ids, "read")),
        signature(original, read));
    // The alternate call uses valid package pins. Derive matching obligations
    // with that call as the sole build root, then restore the conflicting root.
    let mut isolated = layout_conflict.clone();
    isolated.tables.get_mut("bindings").unwrap().retain(|_, row| row["impl_hash"] != make);
    let linked = author.combined_package(&isolated).unwrap();
    let calls = author.exact_call_rows(&isolated, &linked).unwrap();
    assert!(!calls.is_empty());
    layout_conflict.tables.insert("verification_obligations".into(), calls);

    let net_layout = types["net"].as_str().unwrap();
    let host_layout = types["host"].as_str().unwrap();
    for (name, program, expected) in [
        ("unknown-type", unknown_body, vec!["structure_types", MISSING_PIN]),
        ("wrong-result", wrong_signature, vec!["exact field value has a different type from its use"]),
        ("unknown-callee", unknown_call, vec!["unknown exact call implementation"]),
        ("conflicting-layout", layout_conflict, vec!["conflicting layouts", net_layout, host_layout,
            "make_wire", "read_wire", "layout_host.read -> body"]),
    ] {
        let path = source.path().join(name);
        llmlang_spg::save(&path, &program.package(), SaveOptions::default()).unwrap();
        let loaded = llmlang_spg::load(&path, VERSIONS, LoadOptions::default()).unwrap();
        assert_eq!(loaded.tables, program.tables);
        let id = snapshot_id(&program).unwrap();
        write_atomic(&path.join("package.json"), &PackageMetadata {
            name: program.name, selection: program.selection, snapshot_id: id.clone(),
        }).unwrap();
        let before = archive_bytes(&path);
        let fresh = private_state_directory();
        let mut reader = Server::open(fresh.path()).unwrap();
        import_dependencies(&mut reader, &dependencies);
        let refusal = reader.call("import_package", json!({"path": path})).unwrap_err();
        assert_eq!(refusal.code, "ValidationFailed", "{name}: {refusal}");
        for text in expected {
            assert!(refusal.message.contains(text), "{name}: {refusal}");
        }
        assert!(!reader.state.snapshots.contains_key(&id));
        assert_eq!(archive_bytes(&path), before);
    }
}
