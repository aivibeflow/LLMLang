//! Integration tests of the unified migration over the historical profiles:
//! the dependency family (plan item 109) and the native-import family (plan
//! item 110): the end-to-end chain, the fail-closed refusal gates, the
//! linkage-policy mapping through the proven evidence, the V15 inline
//! c_import materialization, the identity preservation, the staged swap and
//! the journal recovery.

use super::*;
use crate::tests::private_state_directory;
use serde_json::json;
use std::os::unix::fs::PermissionsExt;

const EDITION: &str = llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION;
const SIMD: &str = llmlang_spg::SIMD_LANGUAGE_VERSION;
const MACOS_ABI: &str = llmlang_spg::MACOS_AARCH64_C_ABI;
const LINUX_ABI: &str = llmlang_spg::LINUX_X86_64_C_ABI;

fn abi_proof(abi: &str) -> Value {
    // Cite the actual historical ABI classifier in the fixture witness.
    json!({
        "abi": abi, "calling_convention": "C",
        "source_digest": format!("{:x}", Sha256::digest(include_bytes!("../../library/c_abi.rs"))),
        "witness": "Historical C provider conventions in draft/src/library/c_abi.rs",
    })
}

fn linux_evidence() -> Value {
    json!({
        "kind": EVIDENCE_KIND, "system_linkages": [], "abi_proofs": [abi_proof(LINUX_ABI)],
    })
}

/// Author a historical fixture package through the production workspace API:
/// a label, optional dependency pins, one contract, and the supplied extra
/// operations (constants, imports, functions).
fn author_fixture(
    server: &mut Server,
    name: &str,
    dependencies: &[(&str, &str)],
    operations: &[Value],
) -> Program {
    author_historical_fixture(server, name, EDITION, "1", dependencies, operations)
}

fn author_historical_fixture(
    server: &mut Server,
    name: &str,
    edition: &str,
    version: &str,
    dependencies: &[(&str, &str)],
    operations: &[Value],
) -> Program {
    let workspace = server
        .call("create_package", json!({"name": name, "language_version": edition}))
        .unwrap();
    let id = workspace["workspace_id"].as_str().unwrap().to_owned();
    let mut ops = vec![json!({"op": "set_version", "version": version, "expected_version": null})];
    for (dep, version) in dependencies {
        ops.push(json!({
            "op": "pin_dependency", "name": dep, "version": version, "expected_version": null,
        }));
    }
    ops.push(json!({"op": "put_contract", "id": "plain", "rules": []}));
    ops.extend(operations.iter().cloned());
    server
        .call("apply_change_set", json!({
            "workspace_id": id,
            "expected_revision": 0,
            "idempotency_key": format!("fixture-{name}"),
            "operations": ops,
        }))
        .unwrap();
    server.state.workspaces.remove(&id).unwrap().program
}

/// Author a unified fixture package with an alias label (the provider an
/// earlier migration run would have published beside its retired historical
/// snapshot).
fn author_unified_fixture(server: &mut Server, name: &str, edition: &str, label: &str) -> Program {
    let workspace = server
        .call("create_package", json!({
            "name": name, "language_version": edition, "unified": true,
        }))
        .unwrap();
    let id = workspace["workspace_id"].as_str().unwrap().to_owned();
    server
        .call("apply_change_set", json!({
            "workspace_id": id,
            "expected_revision": 0,
            "idempotency_key": format!("unified-{name}"),
            "operations": [
                {"op": "set_version", "version": label, "expected_version": null},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_constant", "id": "c1", "name": format!("{name}.level"),
                 "type": "I64", "value": "3"},
            ],
        }))
        .unwrap();
    server.state.workspaces.remove(&id).unwrap().program
}

/// Publish a fixture program into the catalog and the package tree the way a
/// committed publication would.
fn publish_fixture(server: &mut Server, program: Program) -> String {
    let id = catalog_key(&program).unwrap();
    let path = server.package_path(&program).unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    llmlang_spg::save(&path, &program.package(), SaveOptions { write_text_dump: false }).unwrap();
    write_package_metadata(&path, &program).unwrap();
    server.state.snapshots.insert(id.clone(), program);
    id
}

fn seal_fixture(server: &Server) {
    server.storage.save_state(&server.state).unwrap();
}

fn mapped_key(report: &Value, old: &str) -> String {
    let inputs = &report["publications"][old];
    assert_eq!(inputs.as_object().unwrap().len(), 3);
    assert!(inputs["imports"].is_object());
    llmlang_spg::check_hash(inputs["version_hash"].as_str().unwrap()).unwrap();
    unified_key(inputs["package"].as_str().unwrap())
}

fn state_file(root: &Path) -> PathBuf {
    let historical = root.join("state.json");
    let unified = root.join("state.pb");
    assert_ne!(historical.exists(), unified.exists(), "expected one state file");
    if unified.exists() { unified } else { historical }
}

/// Insert one crafted program into the catalog the way an archived broken
/// catalog would carry it: the package directory carries agreeing metadata,
/// the snapshot identity is computed over the tables, and the program is
/// sealed into the state without the SPG save validation the intact
/// publication path applies.
fn publish_crafted_fixture(server: &mut Server, program: Program) -> String {
    let id = snapshot_id(&program).unwrap();
    let path = server.package_path(&program).unwrap();
    fs::create_dir_all(&path).unwrap();
    write_atomic(
        &path.join("package.json"),
        &PackageMetadata {
            name: program.name.clone(),
            selection: program.selection.clone(),
            snapshot_id: id.clone(),
        },
    )
    .unwrap();
    server.state.snapshots.insert(id.clone(), program);
    id
}

/// The digest of every file under a directory tree, keyed by relative path.
fn digest_tree(path: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, prefix: &str, out: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let child = if prefix.is_empty() {
                entry.file_name().to_string_lossy().into_owned()
            } else {
                format!("{prefix}/{}", entry.file_name().to_string_lossy())
            };
            let path = entry.path();
            if path.is_dir() {
                walk(&path, &child, out);
            } else {
                out.insert(child, format!("{:x}", Sha256::digest(fs::read(&path).unwrap())));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(path, "", &mut out);
    out
}

fn file_digest(path: &Path) -> String {
    format!("{:x}", Sha256::digest(fs::read(path).unwrap()))
}

/// The provider chain fixture: a builtin-like constants package, a V17
/// provider with one static_archive import row and an exact dependency, and
/// a consumer with exact dependencies on both.
fn chain_fixture(directory: &Path) -> (String, String, String, String, String) {
    let mut server = Server::open_with_store(directory, StateStore::Json).unwrap();
    let builtin = author_fixture(&mut server, "fixture_builtin", &[], &[
        json!({"op": "put_constant", "id": "c1", "name": "fixture_builtin.level",
               "type": "I64", "value": "42"}),
    ]);
    let builtin_id = publish_fixture(&mut server, builtin);
    let provider = author_fixture(&mut server, "fixture_provider", &[("fixture_builtin", "1")], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": LINUX_ABI, "library": "support", "linkage": "static_archive"}}),
        json!({"op": "put_constant", "id": "c1", "name": "fixture_provider.level",
               "type": "I64", "value": "7"}),
    ]);
    let provider_import_hash = provider.tables["imports"]
        .keys()
        .next()
        .unwrap()
        .clone();
    let provider_id = publish_fixture(&mut server, provider);
    let consumer = author_fixture(
        &mut server,
        "fixture_consumer",
        &[("fixture_provider", "1"), ("fixture_builtin", "1")],
        &[json!({"op": "put_constant", "id": "c1", "name": "fixture_consumer.level",
                 "type": "I64", "value": "1"})],
    );
    let consumer_id = publish_fixture(&mut server, consumer);
    seal_fixture(&server);
    let state_digest = file_digest(&server.root.join("state.json"));
    drop(server);
    (
        builtin_id,
        provider_id,
        consumer_id,
        provider_import_hash,
        state_digest,
    )
}

/// The three historical package directories, byte for byte.
fn historical_digests(directory: &Path) -> BTreeMap<String, String> {
    let packages = digest_tree(&directory.join("packages"));
    packages
        .into_iter()
        .filter(|(path, _)| {
            path.starts_with("fixture_builtin/1/")
                || path.starts_with("fixture_provider/1/")
                || path.starts_with("fixture_consumer/1/")
        })
        .collect()
}

fn assert_nothing_written(directory: &Path, state_digest: &str) {
    let state = file_digest(&state_file(directory));
    assert_eq!(state, state_digest, "the state file changed");
    assert!(!directory.join(MAPPING_FILE).exists(), "the mapping was written");
    assert!(!directory.join(STAGING_DIR).exists(), "the staging survived");
    assert!(!directory.join(JOURNAL_FILE).exists(), "the journal survived");
}

/// A digest of one witness evidence record (MP-3).
fn witness_digest(record: &Value) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(record).unwrap()))
}

/// Rewrite one historical function row's source body and re-derive its
/// historical identity under the same formula (BD-1): the archive shape a
/// crafted body carries. Returns the program and the new historical key.
fn rebody_fixture(
    mut program: Program,
    old_impl: &str,
    body: String,
    scope: (&str, &str),
) -> (Program, String) {
    let (signature_typed, contract) = {
        let view = program.package();
        let row = &view.tables["functions"][old_impl];
        let signature_hash = row["function_signature_hash"].as_str().unwrap().to_owned();
        let text = view.tables["function_signatures"][&signature_hash]
            ["function_signature_content"]
            .as_str()
            .unwrap()
            .to_owned();
        let signature =
            llmlang_spg::resolve_function_signature(&view.manifest, &signature_hash, &text)
                .unwrap();
        (
            signature.typed,
            row["provided_contract_hash"].as_str().unwrap().to_owned(),
        )
    };
    let body_value = json!(body);
    let new_impl =
        changes::function_identity(&signature_typed, &body_value, &contract, scope).unwrap();
    {
        let functions = program.tables.get_mut("functions").unwrap();
        let mut row = functions.remove(old_impl).unwrap();
        row["canonical_body"] = body_value;
        row["arch"] = json!(scope.0);
        row["os"] = json!(scope.1);
        row["impl_hash"] = json!(new_impl);
        functions.insert(new_impl.clone(), row);
    }
    (program, new_impl)
}

#[test]
fn migrates_the_dependency_chain_and_preserves_historical_identities() {
    let directory = private_state_directory();
    let (builtin_id, provider_id, consumer_id, _import_hash, _state) =
        chain_fixture(directory.path());
    let historical = historical_digests(directory.path());
    assert!(!historical.is_empty());

    // SC-4: a pending historical workspace and artifacts are outside the
    // conversion set, even when every published snapshot is in scope.
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    server.call("create_package", json!({"name":"pending", "language_version":EDITION})).unwrap();
    let pending = serde_json::to_value(&server.state.workspaces).unwrap();
    let sequence = server.state.sequence;
    let artifacts = directory.path().join("artifacts");
    fs::create_dir_all(&artifacts).unwrap();
    fs::write(artifacts.join("untouched"), b"original").unwrap();
    let original = digest_tree(&artifacts);
    seal_fixture(&server);
    drop(server);

    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let converted = report["converted"].as_array().unwrap();
    assert_eq!(converted.len(), 3, "{report}");
    let builtin_new = mapped_key(&report, &builtin_id);
    let provider_new = mapped_key(&report, &provider_id);
    let consumer_new = mapped_key(&report, &consumer_id);
    assert_ne!(builtin_new, builtin_id);
    assert_ne!(provider_new, provider_id);
    assert_ne!(consumer_new, consumer_id);

    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    assert_eq!(serde_json::to_value(&reopened.state.workspaces).unwrap(), pending);
    assert_eq!(reopened.state.sequence, sequence);
    assert_eq!(digest_tree(&artifacts), original);
    // The historical snapshots keep their identities and sit beside the
    // unified ones (additive coexistence).
    assert!(reopened.state.snapshots.contains_key(&builtin_id));
    assert!(reopened.state.snapshots.contains_key(&provider_id));
    assert!(reopened.state.snapshots.contains_key(&consumer_id));
    for new_id in [&builtin_new, &provider_new, &consumer_new] {
        let program = &reopened.state.snapshots[new_id];
        assert!(program.unified, "{new_id}");
        assert_eq!(program.selection.binding_version, None);
        assert!(program.selection.publication_projection);
        assert!(program.manifest.dependencies.is_empty());
        assert!(llmlang_spg::unified_table_layout(&program.tables));
    }
    // The exact old-to-new version mapping: every dependency label became the
    // provider's own content-addressed VersionHash — never a hash reading of
    // the label and never an approximate match.
    let consumer = &reopened.state.snapshots[&consumer_new];
    let imports =
        llmlang_spg::unified_imports::from_rows(&consumer.tables["imports"], true).unwrap();
    let provider_version =
        Server::unified_version_hash(&reopened.state.snapshots[&provider_new])
            .unwrap()
            .to_owned();
    let builtin_version =
        Server::unified_version_hash(&reopened.state.snapshots[&builtin_new])
            .unwrap()
            .to_owned();
    assert_eq!(imports.len(), 2, "{imports:?}");
    assert_eq!(
        imports
            .iter()
            .find(|row| row.library == "fixture_provider")
            .unwrap()
            .version
            .as_deref(),
        Some(provider_version.as_str())
    );
    assert_eq!(
        imports
            .iter()
            .find(|row| row.library == "fixture_builtin")
            .unwrap()
            .version
            .as_deref(),
        Some(builtin_version.as_str())
    );
    // IM-4: the static_archive provider becomes static_library_only without a
    // version and without evidence.
    let provider = &reopened.state.snapshots[&provider_new];
    let provider_imports =
        llmlang_spg::unified_imports::from_rows(&provider.tables["imports"], true).unwrap();
    let support = provider_imports
        .iter()
        .find(|row| row.library == "support")
        .unwrap();
    assert_eq!(support.kind, llmlang_spg::unified_imports::ImportType::StaticLibraryOnly);
    assert_eq!(support.version, None);
    // INV-1: the historical package directories are byte for byte unchanged.
    assert_eq!(historical_digests(directory.path()), historical);
    // Check exact import pins in the returned selection and the stored trace.
    let consumer_inputs = &report["publications"][&consumer_id];
    assert_eq!(consumer_inputs, &json!({
        "package": "fixture_consumer",
        "version_hash": Server::unified_version_hash(consumer).unwrap(),
        "imports": {
            "fixture_provider:native_package": provider_version,
            "fixture_builtin:native_package": builtin_version,
        },
    }));
    assert_eq!(report["publications"][&provider_id]["imports"], json!({
        "fixture_builtin:native_package": builtin_version, "support:static_library_only": null,
    }));
    assert!(directory.path().join("state.pb").is_file());
    assert!(!directory.path().join("state.json").exists());
    for path in ["state.pb", MAPPING_FILE, "packages/fixture_consumer/@unified/package.pb"] {
        let bytes = fs::read(directory.path().join(path)).unwrap();
        assert!(serde_json::from_slice::<Value>(&bytes).is_err());
        llmlang_spg::decode_object(&bytes).unwrap();
    }
    let mapping: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
    assert_eq!(mapping["kind"], MAPPING_KIND);
    assert_eq!(mapping["algorithm"], ALGORITHM_TAG);
    let records = mapping["packages"].as_array().unwrap();
    assert_eq!(records.len(), 3);
    let consumer_record = records
        .iter()
        .find(|record| record["package"] == "fixture_consumer")
        .unwrap();
    assert_eq!(consumer_record["old_snapshot_id"], consumer_id);
    assert_eq!(consumer_record["package"], consumer_inputs["package"]);
    assert_eq!(consumer_record["new_version_hash"], consumer_inputs["version_hash"]);
    assert_eq!(consumer_record["import_pins"], consumer_inputs["imports"]);
    assert_eq!(consumer_record["derived_calls"], json!([]));
    assert_eq!(consumer_record["old_version_label"], "1");
    let dependency_records = consumer_record["imports"].as_array().unwrap();
    assert_eq!(dependency_records.len(), 2);
    assert!(dependency_records.iter().all(|record| record["old_kind"] == "dependency"));
    assert!(dependency_records
        .iter()
        .all(|record| record["source"] == "run"));
    assert!(dependency_records.iter().all(|record| record["version"].is_string()));
    // The historical label hash stays in the record as replay metadata: the
    // old_version_hash is the historical VERSIONS key, distinct from the
    // content-addressed new one.
    let historical_consumer = &reopened.state.snapshots[&consumer_id];
    assert_eq!(
        consumer_record["old_version_hash"].as_str().unwrap(),
        historical_consumer.tables["versions"].keys().next().unwrap()
    );
    assert_ne!(
        consumer_record["old_version_hash"],
        consumer_record["new_version_hash"]
    );
    // Each exact selected version is the provider record's own new_version_hash —
    // the same value the IMPORTS row carries above (MP-1 traceability).
    let provider_record = records
        .iter()
        .find(|record| record["package"] == "fixture_provider")
        .unwrap();
    let builtin_record = records
        .iter()
        .find(|record| record["package"] == "fixture_builtin")
        .unwrap();
    assert_eq!(provider_record["new_version_hash"], json!(provider_version));
    assert_eq!(builtin_record["new_version_hash"], json!(builtin_version));
    assert_eq!(
        dependency_records
            .iter()
            .find(|record| record["old_key"] == json!("fixture_provider@1"))
            .unwrap()["version"],
        provider_record["new_version_hash"],
    );
    assert_eq!(
        dependency_records
            .iter()
            .find(|record| record["old_key"] == json!("fixture_builtin@1"))
            .unwrap()["version"],
        builtin_record["new_version_hash"],
    );
}

/// A075 label neutrality and the MG-5 coalescing (plan item 115): two
/// historical snapshots of one package that differ only in their binding
/// version labels carry identical content and convert into one publication.
/// Neither label appears in the stamped manifest. The mapping records both
/// historical identities and the second conversion reuses the destination.
#[test]
fn two_labels_of_one_content_collapse_into_one_version_hash() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let author = |server: &mut Server, label: &str| -> Program {
        let workspace = server
            .call("create_package", json!({
                "name": "fixture_alias", "language_version": EDITION,
            }))
            .unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        server
            .call("apply_change_set", json!({
                "workspace_id": id,
                "expected_revision": 0,
                "idempotency_key": format!("fixture-alias-{label}"),
                "operations": [
                    {"op": "set_version", "version": label, "expected_version": null},
                    {"op": "put_contract", "id": "plain", "rules": []},
                    {"op": "put_constant", "id": "c1", "name": "fixture_alias.level",
                     "type": "I64", "value": "5"},
                ],
            }))
            .unwrap();
        server.state.workspaces.remove(&id).unwrap().program
    };
    let first = author(&mut server, "1");
    let second = author(&mut server, "1.0");
    let first_id = publish_fixture(&mut server, first);
    let second_id = publish_fixture(&mut server, second);
    assert_ne!(first_id, second_id);
    seal_fixture(&server);
    drop(server);

    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    // The second conversion reuses the first publication.
    assert_eq!(report["converted"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(report["reused"].as_array().unwrap().len(), 1, "{report}");
    let new_id = mapped_key(&report, &first_id);
    assert_eq!(
        mapped_key(&report, &second_id),
        new_id,
        "{report}"
    );

    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // The two historical snapshots sit beside exactly one unified output,
    // whose selection carries no label.
    assert!(reopened.state.snapshots.contains_key(&first_id));
    assert!(reopened.state.snapshots.contains_key(&second_id));
    let unified: Vec<&Program> = reopened
        .state
        .snapshots
        .values()
        .filter(|program| program.unified)
        .collect();
    assert_eq!(unified.len(), 1, "{}", reopened.state.snapshots.len());
    let program = unified[0];
    assert_eq!(program.selection.binding_version, None);
    assert!(program.selection.publication_projection);
    let version_hash = Server::unified_version_hash(program).unwrap().to_owned();

    // The stamped manifest carries neither label: the typed projection has
    // no label member, and the serialized document names no label value.
    let manifest = &program.tables["versions"][&version_hash]["selected_manifest"];
    let serialized = serde_json::to_string(manifest).unwrap();
    assert!(!serialized.contains(r#""1""#), "{serialized}");
    assert!(!serialized.contains(r#""1.0""#), "{serialized}");

    // The mapping records both historical identities beside the one
    // conversion: two labels, two old snapshot IDs, two distinct historical
    // version hashes — one new VersionHash.
    let mapping: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
    let records = mapping["packages"].as_array().unwrap();
    assert_eq!(records.len(), 2, "{mapping}");
    assert_eq!(records[0]["package"], program.name);
    assert_eq!(records[1]["package"], program.name);
    assert_eq!(report["publications"][&first_id], report["publications"][&second_id]);
    assert_eq!(records[0]["new_version_hash"], json!(version_hash));
    assert_eq!(records[1]["new_version_hash"], json!(version_hash));
    let mut labels: Vec<&str> = records
        .iter()
        .map(|record| record["old_version_label"].as_str().unwrap())
        .collect();
    labels.sort_unstable();
    assert_eq!(labels, ["1", "1.0"]);
    let old_ids: BTreeSet<&str> = records
        .iter()
        .map(|record| record["old_snapshot_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        old_ids,
        BTreeSet::from([first_id.as_str(), second_id.as_str()])
    );
    for old in [&first_id, &second_id] {
        let historical = &reopened.state.snapshots[old];
        let record = records
            .iter()
            .find(|record| record["old_snapshot_id"] == json!(old))
            .unwrap();
        assert_eq!(
            record["old_version_hash"].as_str().unwrap(),
            historical.tables["versions"].keys().next().unwrap()
        );
        assert_ne!(record["old_version_hash"], record["new_version_hash"]);
    }
}

/// MG-5 (plan item 115): two historical snapshots of one package with
/// distinct content are content-addressed to distinct VersionHashes, and the
/// one-unified-output rule refuses the run before anything is written — the
/// conversion never coalesces or silently prefers unequal content.
#[test]
fn distinct_contents_of_one_package_refuse_the_second_output() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    for (label, value) in [("1", "5"), ("1.0", "6")] {
        let workspace = server
            .call("create_package", json!({
                "name": "fixture_diverge", "language_version": EDITION,
            }))
            .unwrap();
        let id = workspace["workspace_id"].as_str().unwrap().to_owned();
        server
            .call("apply_change_set", json!({
                "workspace_id": id,
                "expected_revision": 0,
                "idempotency_key": format!("fixture-diverge-{label}"),
                "operations": [
                    {"op": "set_version", "version": label, "expected_version": null},
                    {"op": "put_contract", "id": "plain", "rules": []},
                    {"op": "put_constant", "id": "c1", "name": "fixture_diverge.level",
                     "type": "I64", "value": value},
                ],
            }))
            .unwrap();
        let program = server.state.workspaces.remove(&id).unwrap().program;
        publish_fixture(&mut server, program);
    }
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);

    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(
        error
            .message
            .starts_with("package fixture_diverge converts to distinct unified outputs "),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
}

/// Equal versions and import pins alone cannot justify discarding a
/// different private body during a many-to-one conversion.
#[test]
fn matching_version_does_not_coalesce_different_unselected_rows() {
    let directory = private_state_directory();
    let root = directory.path();
    let mut server = Server::open_with_store(root, StateStore::Json).unwrap();
    let name = "fixture_private";
    let mut sources = Vec::new();
    for label in ["1", "2"] {
        let program = author_historical_fixture(&mut server, name, EDITION, label, &[], &[
            json!({"op": "put_function", "id": "entry", "signature": "() -> I32",
                "canonical_body": "{ return 0i32; }", "provided_contract": {"local": "plain"}}),
            json!({"op": "put_function", "id": "unused", "signature": "() -> I32",
                "canonical_body": format!("{{ return {label}i32; }}"), "provided_contract": {"local": "plain"}}),
            json!({"op": "set_entry_point", "implementation": {"local": "entry"},
                "expected_implementation": null}),
        ]);
        sources.push((label, publish_fixture(&mut server, program)));
    }
    seal_fixture(&server);
    drop(server);

    // Converting each version on its own is valid. Both give the same
    // build selection, while their complete function tables differ.
    let mut outputs = Vec::new();
    for (label, old) in sources {
        let scope = [(name.to_owned(), label.to_owned())];
        let report = Server::migrate_unified_copy(root, None, Some(&scope)).unwrap();
        let server = Server::open_with_store(root, StateStore::Json).unwrap();
        let current = &server.state.snapshots[&mapped_key(&report, &old)];
        outputs.push((report["publications"][&old].clone(), current.tables["functions"].clone()));
    }
    assert_eq!(outputs[0].0, outputs[1].0);
    assert_ne!(outputs[0].1, outputs[1].1);
    let before = digest_tree(root);
    let error = Server::migrate_unified_copy(root, None, None).unwrap_err();
    assert!(error.message.contains("distinct unified outputs"), "{error}");
    assert_eq!(before, digest_tree(root));
}

#[test]
fn a_second_run_reuses_the_converted_publications() {
    let directory = private_state_directory();
    let (builtin_id, provider_id, consumer_id, _import, _state) = chain_fixture(directory.path());
    let first = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let second = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    assert_eq!(second["reused"].as_array().unwrap().len(), 3, "{second}");
    assert_eq!(second["converted"].as_array().unwrap().len(), 0);
    assert_eq!(first["publications"], second["publications"]);
    // The mapping stays deterministic across the repetition (RF-46 compares
    // the re-derived values with the stored records).
    let mapping_before: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
    assert_eq!(mapping_before["packages"].as_array().unwrap().len(), 3);
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    for old in [&builtin_id, &provider_id, &consumer_id] {
        assert!(reopened.state.snapshots.contains_key(old));
    }
    assert_eq!(reopened.state.snapshots.len(), 9);
}

#[test]
fn equal_inputs_produce_byte_identical_outputs() {
    let first_dir = private_state_directory();
    let second_dir = private_state_directory();
    for directory in [first_dir.path(), second_dir.path()] {
        chain_fixture(directory);
        Server::migrate_unified_copy(directory, None, None).unwrap();
    }
    // The staged state files, the mapping documents and the unified package
    // trees are byte-identical (INV-4, DT-4: the run tables are empty).
    assert_eq!(
        fs::read(first_dir.path().join("state.pb")).unwrap(),
        fs::read(second_dir.path().join("state.pb")).unwrap()
    );
    assert_eq!(
        fs::read(first_dir.path().join(MAPPING_FILE)).unwrap(),
        fs::read(second_dir.path().join(MAPPING_FILE)).unwrap()
    );
    let first = digest_tree(&first_dir.path().join("packages"));
    let second = digest_tree(&second_dir.path().join("packages"));
    assert_eq!(first, second);
}

#[test]
fn a_dependency_cycle_refuses_with_its_chain() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // The apply path validates every dependency pin, so the cycle is
    // reconstructed the way an archived broken catalog would carry it: the
    // manifests gain the pins after authoring, before the identities are
    // computed.
    let mut left = author_fixture(&mut server, "fixture_left", &[], &[]);
    left.manifest
        .dependencies
        .insert("fixture_right".into(), "1".into());
    let left_id = publish_fixture(&mut server, left);
    let mut right = author_fixture(&mut server, "fixture_right", &[], &[]);
    right
        .manifest
        .dependencies
        .insert("fixture_left".into(), "1".into());
    let right_id = publish_fixture(&mut server, right);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);

    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(
        error.message.starts_with("dependency cycle in the old catalog: "),
        "{error}"
    );
    // The chain runs from the first occurrence of the repeated snapshot to
    // its repetition: the smallest snapshot opens and closes it.
    let (first, second) = if left_id < right_id {
        (&left_id, &right_id)
    } else {
        (&right_id, &left_id)
    };
    assert_eq!(
        error.message,
        format!("dependency cycle in the old catalog: {first} requires {second} requires {first}"),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn preconditions_refuse_the_offline_copy() {
    // RF-01: a pending commit.
    let directory = private_state_directory();
    write_atomic(&directory.path().join("pending.json"), &json!({"state": {}})).unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "state must be an offline copy with no pending commit");

    let directory = private_state_directory();
    write_object(&directory.path().join("pending.pb"), &json!({})).unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "state must be an offline copy with no pending commit");

    // RF-02: SQLite is outside the offline file-store migration.
    let directory = private_state_directory();
    write_atomic(&directory.path().join("state.sqlite3"), &json!({})).unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "state migration requires the file state store (alias json)");

    // RF-03 / AT-11: recovery must not touch the live writer's journal.
    let directory = private_state_directory();
    let _writer = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    write_object(&directory.path().join(JOURNAL_FILE), &json!({})).unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "state directory is already in use");
    assert!(directory.path().join(JOURNAL_FILE).exists());

    // RF-03: a directory that is not private to its owner.
    let directory = private_state_directory();
    fs::set_permissions(
        directory.path(),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "state directory must be private to its owner");
}

#[test]
fn an_interrupted_run_replays_its_journal() {
    let directory = private_state_directory();
    chain_fixture(directory.path());
    // A leftover scratch tree and the journal of an interrupted run before
    // the swap: the previous generation is intact, so the replay removes
    // both and the run proceeds.
    let staging = directory.path().join(STAGING_DIR);
    fs::create_dir_all(staging.join("packages")).unwrap();
    fs::write(staging.join("packages/leftover"), b"junk").unwrap();
    write_object(
        &directory.path().join(JOURNAL_FILE),
        &json!({"kind": JOURNAL_KIND, "staging": STAGING_DIR, "artifacts": ARTIFACTS}),
    )
    .unwrap();
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    assert_eq!(report["converted"].as_array().unwrap().len(), 3);
    assert!(!directory.path().join(JOURNAL_FILE).exists());
    assert!(!staging.exists());

    // AT-11: a directory that still carries a journal is not opened.
    write_object(
        &directory.path().join(JOURNAL_FILE),
        &json!({"kind": JOURNAL_KIND, "staging": STAGING_DIR, "artifacts": ARTIFACTS}),
    )
    .unwrap();
    let error = Server::open_with_store(directory.path(), StateStore::Json)
        .err()
        .expect("the open must refuse a journaled directory");
    assert_eq!(
        error.message,
        "state directory carries an unfinished migration journal"
    );

    // RF-04: a journal that cannot be replayed.
    write_object(
        &directory.path().join(JOURNAL_FILE),
        &json!({"kind": "other", "staging": STAGING_DIR}),
    )
    .unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(
        error
            .message
            .starts_with("migration journal cannot be replayed: "),
        "{error}"
    );
}

#[test]
fn an_interrupted_swap_rolls_forward() {
    let directory = private_state_directory();
    chain_fixture(directory.path());
    // The crash state between the first two renames of AT-7: the package
    // tree was swapped away, the staged tree is complete and verified.
    let staging = directory.path().join(STAGING_DIR);
    fs::create_dir_all(&staging).unwrap();
    upgrade::copy_package_entry(
        &directory.path().join("packages"),
        &staging.join("packages"),
    )
    .unwrap();
    let source: State = read_json(&directory.path().join("state.json")).unwrap();
    write_object(&staging.join("state.pb"), &source).unwrap();
    fs::rename(
        directory.path().join("packages"),
        directory.path().join("packages.previous"),
    )
    .unwrap();
    write_object(&staging.join(MAPPING_FILE), &json!({
        "kind": MAPPING_KIND, "algorithm": ALGORITHM_TAG, "packages": [],
    })).unwrap();
    let journal = migration_journal(&staging).unwrap();
    write_object(&directory.path().join(JOURNAL_FILE), &journal).unwrap();

    // Recovery must validate all artifacts before the first remaining
    // rename, even when only the final mapping was changed after the crash.
    let saved = fs::read(staging.join(MAPPING_FILE)).unwrap();
    fs::write(staging.join(MAPPING_FILE), b"changed").unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(error.message.contains("migration artifact digest mismatch"), "{error}");
    assert!(staging.join("packages").exists());
    assert!(directory.path().join("packages.previous").exists());
    fs::write(staging.join(MAPPING_FILE), saved).unwrap();
    // Install the exact mapping ahead of packages and state. Every digest
    // matches, but no interruption of the ordered swap can produce this.
    let live_mapping = directory.path().join(MAPPING_FILE);
    fs::rename(staging.join(MAPPING_FILE), &live_mapping).unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(error.message.contains("out-of-order migration artifact"), "{error}");
    assert!(staging.join("packages").is_dir() && staging.join("state.pb").is_file());
    assert!(directory.path().join("packages.previous").is_dir());
    assert!(directory.path().join(JOURNAL_FILE).is_file());
    fs::rename(&live_mapping, staging.join(MAPPING_FILE)).unwrap();

    let mut altered = journal.clone();
    altered["artifacts"] = json!(["packages"]);
    write_object(&directory.path().join(JOURNAL_FILE), &altered).unwrap();
    assert!(Server::migrate_unified_copy(directory.path(), None, None).unwrap_err()
        .message.contains("unrecognized migration journal"));
    write_object(&directory.path().join(JOURNAL_FILE), &journal).unwrap();

    // The replay completes the remaining renames and the run proceeds on the
    // recovered generation.
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    assert_eq!(report["converted"].as_array().unwrap().len(), 3);
    assert!(!directory.path().join("packages.previous").exists());
    assert!(!directory.path().join(JOURNAL_FILE).exists());
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    assert_eq!(reopened.state.snapshots.len(), 9);
}

#[test]
fn a_scope_without_a_version_migration_refuses() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // The provider an earlier run already migrated: a unified publication with
    // the alias label the historical resolver still matches.
    let provider = author_unified_fixture(&mut server, "fixture_provider", EDITION, "1");
    let provider_id = publish_fixture(&mut server, provider);
    // The consumer's archived manifest pins the provider label; the alias
    // resolves it to the already unified provider.
    let mut consumer = author_fixture(&mut server, "fixture_consumer", &[], &[]);
    consumer
        .manifest
        .dependencies
        .insert("fixture_provider".into(), "1".into());
    let consumer_id = publish_fixture(&mut server, consumer);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.pb"));
    drop(server);
    assert!(provider_id != consumer_id);

    // RF-06: a scope name that resolves to no historical snapshot.
    let error = Server::migrate_unified_copy(
        directory.path(),
        None,
        Some(&[("missing".to_owned(), "1".to_owned())]),
    )
    .unwrap_err();
    assert_eq!(
        error.message,
        "scope selects missing@1, which is absent or not historical"
    );

    // The provider is already unified (SC-3: never converted again), so the
    // scoped consumer has no version migration for its dependency (RF-17).
    let report = Server::migrate_unified_copy(
        directory.path(),
        None,
        Some(&[("fixture_consumer".to_owned(), "1".to_owned())]),
    );
    let error = report.unwrap_err();
    assert_eq!(
        error.message,
        "missing version migration for fixture_provider@1"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn registered_system_signatures_replay_only_in_the_historical_profile() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // Catalog projection of draft/packages/builtin at 0d2596a2ee3d49086db4740da5824fc49e6e3e54.
    // Recompute the immutable registration before admitting any historical
    // dependency. This test never runs a development-era reader or compiler.
    let provider: Program = serde_json::from_slice(include_bytes!(
        "../../../build/server/tests/fixtures/archived_builtin_0_3_4.json"
    )).unwrap();
    assert_eq!(snapshot_id(&provider).unwrap(), ARCHIVED_BUILTIN_0_3_4);
    assert_eq!(provider.manifest.language_version, SIMD);
    let callee = "cc68ebd0dec2bd53dbfbfdfea443c14d49770252dae4255e25d52c30661f9aba";
    let source = "{ if code < 0i32 { builtin::trap(); } return code; }";
    assert_eq!(publish_fixture(&mut server, provider.clone()), ARCHIVED_BUILTIN_0_3_4);
    let consumer = author_fixture(&mut server, "fixture_consumer", &[], &[
        json!({"op": "put_function", "id": "caller", "signature": "(code: I32) -> I32",
               "canonical_body": "{ return code; }", "provided_contract": {"local": "plain"}}),
    ]);
    let original = consumer.tables["functions"].keys().next().unwrap().clone();
    let (mut consumer, caller) = rebody_fixture(consumer, &original, source.into(), ("", ""));
    consumer.manifest.dependencies.insert(BUILTIN.into(), "0.3.4".into());
    // A real snapshot with a different digest cannot acquire the exception
    // by copying the name, label and edition.
    // Overlay the differing rows from 0226a91a2610656f6136555cd311a8b1453ef477.
    let mut replacement = provider.clone();
    let delta: Tables = serde_json::from_slice(include_bytes!(
        "../../../build/server/tests/fixtures/archived_builtin_0_3_4_other_rows.json"
    )).unwrap();
    for (name, rows) in delta {
        replacement.tables.get_mut(&name).unwrap().extend(rows);
    }
    let other_id = snapshot_id(&replacement).unwrap();
    assert_eq!(other_id, "dfda566ba6e5739afaee3354e02c9f5112b954a70e73c92d28b703f26ebfa3ee");
    server.state.snapshots.remove(ARCHIVED_BUILTIN_0_3_4).unwrap();
    server.state.snapshots.insert(other_id.clone(), replacement);
    let error = server.dependency_packages(&consumer).err().unwrap();
    assert_eq!(error.code, "UnsupportedProfile");
    server.state.snapshots.remove(&other_id);
    server.state.snapshots.insert(ARCHIVED_BUILTIN_0_3_4.into(), provider.clone());

    // Check linked signatures and the selected call in isolation from code
    // generation for the archive's other operations.
    let check_link = |server: &Server, consumer: &Program| {
        let dependencies = server.dependency_packages(consumer).unwrap();
        let selected = dependencies[ARCHIVED_BUILTIN_0_3_4];
        assert_eq!(snapshot_id(selected).unwrap(), ARCHIVED_BUILTIN_0_3_4);
        let mut linked = consumer.package();
        linked.link_legacy_system_signatures(
            &selected.manifest, &selected.name,
            selected.selection.binding_version.as_deref().unwrap(), &selected.tables,
        ).unwrap();
        linked.tables.get_mut("function_signatures").unwrap()
            .extend(selected.tables["function_signatures"].clone());
        assert_eq!(linked.manifest.language_version, EDITION);
        let original = provider.package();
        assert_eq!(provider.tables["functions"].len(), 113);
        for function in provider.tables["functions"].values() {
            let hash = function["function_signature_hash"].as_str().unwrap();
            assert!(linked.is_legacy_signature(hash));
            assert_eq!(linked.function_signature(function).unwrap(), original.function_signature(function).unwrap());
        }
        assert_eq!(consumer.tables["functions"][&caller]["canonical_body"], source);
        let target = &selected.tables["functions"][callee];
        let required = target["provided_contract_hash"].as_str().unwrap();
        linked.tables.get_mut("functions").unwrap().insert(callee.into(), target.clone());
        linked.tables.get_mut("contracts").unwrap()
            .insert(required.into(), selected.tables["contracts"][required].clone());
        let calls = native::resolved_calls(
            &consumer.name, &linked, &consumer.tables["functions"][&caller],
            &server.native_catalogs(consumer).unwrap(),
        ).unwrap();
        assert_eq!(calls.len(), 1);
        let call = calls.first().unwrap();
        assert_eq!(call.callee_impl_hash, callee);
        assert_eq!(call.required_contract_hash, required);
        obligations::rows(&linked, &BTreeMap::from([(caller.clone(), calls)])).unwrap()
    };
    let calls = check_link(&server, &consumer);
    assert_eq!(calls.len(), 1);
    *consumer.tables.get_mut("verification_obligations").unwrap() = calls.clone();
    let caller_id = publish_fixture(&mut server, consumer);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    let packages = digest_tree(&server.root.join("packages"));
    drop(server);

    // The scoped run visits the historical provider first. It has no
    // adopted unified edition (RF-13), so neither package is published.
    let error = Server::migrate_unified_copy(
        directory.path(), None, Some(&[("fixture_consumer".into(), "1".into())]),
    ).unwrap_err();
    assert_eq!(error.message, format!("language version {SIMD} is not enabled for the unified profile"));
    assert_nothing_written(directory.path(), &state);
    assert_eq!(digest_tree(&directory.path().join("packages")), packages);
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let replay = &reopened.state.snapshots[&caller_id];
    assert_eq!(snapshot_id(replay).unwrap(), caller_id);
    assert_eq!(check_link(&reopened, replay), calls);
    assert_eq!(replay.tables["verification_obligations"], calls);
}

#[test]
fn a_cross_edition_stored_provider_refuses() {
    assert_cross_edition_refused("fixture_provider", "1");
    // O-10: even a matching registered name and historical label do not
    // authorize a content-addressed cross-edition provider.
    assert_cross_edition_refused(BUILTIN, "0.3.4");
}

fn assert_cross_edition_refused(name: &str, label: &str) {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // A unified provider of another edition, published under the alias label
    // the historical consumer still pins.
    // The authoring API enables only the current candidate edition.
    // Stage a stored foreign-edition publication directly for this control.
    let mut provider = author_unified_fixture(&mut server, name, EDITION, label);
    let mut package = provider.package();
    package.manifest.language_version = SIMD.into();
    changes::stamp_unified_selection(&provider.name, &mut package, None, []).unwrap();
    provider.manifest = package.manifest;
    provider.tables = package.tables;
    let provider_hash = Server::unified_version_hash(&provider).unwrap().to_owned();
    publish_fixture(&mut server, provider);
    // The historical authoring API cannot pin a unified provider.
    // Model the archived consumer's exact dependency directly.
    let mut consumer = author_fixture(&mut server, "fixture_consumer", &[], &[]);
    consumer
        .manifest
        .dependencies
        .insert(name.into(), label.into());
    publish_fixture(&mut server, consumer);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.pb"));
    drop(server);

    // Supply the fixture's own VersionHash to exercise RF-18 after RF-17.
    // This synthetic record has no authority to adopt a system provider.
    write_object(
        &directory.path().join(MAPPING_FILE),
        &json!({
            "kind": MAPPING_KIND,
            "algorithm": ALGORITHM_TAG,
            "evidence_digest": format!("{:x}", Sha256::digest([])),
            "packages": [{
                "package": name,
                "language_version": SIMD,
                "old_version_label": label,
                "new_version_hash": provider_hash,
                "import_pins": {},
                "old_snapshot_id": "0".repeat(64),
            }],
        }),
    )
    .unwrap();
    let mapping = file_digest(&directory.path().join(MAPPING_FILE));
    // D-6 (RF-18) gates every cross-edition unified provider.
    let error = Server::migrate_unified_copy(
        directory.path(),
        None,
        Some(&[("fixture_consumer".to_owned(), "1".to_owned())]),
    )
    .unwrap_err();
    assert_eq!(
        error.message,
        format!("cross-edition provider {name} at {label}: the system-package exception is keyed by historical labels")
    );
    // A refusal preserves the original state and input mapping.
    assert_eq!(file_digest(&directory.path().join(MAPPING_FILE)), mapping);
    let current = file_digest(&directory.path().join("state.pb"));
    assert_eq!(current, state, "the state file changed");
    assert!(!directory.path().join(STAGING_DIR).exists(), "the staging survived");
    assert!(!directory.path().join(JOURNAL_FILE).exists(), "the journal survived");
}

#[test]
fn proven_system_linkage_maps_the_policy() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_mac", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": MACOS_ABI, "library": "System", "linkage": "system_library"}}),
        json!({"op": "put_constant", "id": "c1", "name": "fixture_mac.level",
               "type": "I64", "value": "5"}),
    ]);
    let import_hash = package.tables["imports"].keys().next().unwrap().clone();
    publish_fixture(&mut server, package);
    seal_fixture(&server);
    drop(server);

    let witness = json!({
        "import_hash": import_hash,
        "linkage": "shared",
        "source_digest": "ab".repeat(32),
        "witness": "the macOS SDK ships libSystem as a shared library",
    });
    let evidence = json!({
        "kind": EVIDENCE_KIND,
        "system_linkages": [witness],
        "abi_proofs": [],
    });
    let report = Server::migrate_unified_copy(directory.path(), Some(&evidence), None).unwrap();
    let new_id = unified_key(report["converted"][0].as_str().unwrap());
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let program = &reopened.state.snapshots[&new_id];
    let imports = llmlang_spg::unified_imports::from_rows(&program.tables["imports"], true).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].library, "System");
    assert_eq!(
        imports[0].kind,
        llmlang_spg::unified_imports::ImportType::SharedLibraryOnly
    );
    assert_eq!(imports[0].version, None);
    // MP-3: the mapping names the witness record as the source of the policy.
    let mapping: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
    let record = &mapping["packages"][0]["imports"][0];
    assert_eq!(record["old_kind"], "import_hash");
    assert_eq!(record["source"], witness_digest(&witness));
}

#[test]
fn system_linkage_evidence_on_a_static_archive_refuses() {
    let directory = private_state_directory();
    let (_builtin, _provider, _consumer, import_hash, state) = chain_fixture(directory.path());
    let evidence = json!({
        "kind": EVIDENCE_KIND,
        "system_linkages": [{
            "import_hash": import_hash,
            "linkage": "shared",
            "source_digest": "ab".repeat(32),
            "witness": "provider metadata",
        }],
        "abi_proofs": [],
    });
    // RF-21: evidence is attached to a static_archive provider.
    let error =
        Server::migrate_unified_copy(directory.path(), Some(&evidence), None).unwrap_err();
    assert_eq!(
        error.message,
        "unexpected system linkage evidence for a static archive"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn system_library_without_evidence_refuses_the_package() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_sys", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": MACOS_ABI, "library": "System", "linkage": "system_library"}}),
        json!({"op": "put_constant", "id": "c1", "name": "fixture_sys.level",
               "type": "I64", "value": "5"}),
    ]);
    let import_hash = package.tables["imports"].keys().next().unwrap().clone();
    publish_fixture(&mut server, package);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // IM-5 (RF-20): a system_library provider without a proven linkage
    // witness refuses; the migration invents no linkage and no fallback
    // policy.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!("missing proven system linkage for {import_hash}"),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn linkage_witness_selects_the_stated_policy_without_fallback() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // The historical static archive: the provider row itself states the
    // linkage; the conversion needs no evidence and introduces none.
    let archive = author_fixture(&mut server, "fixture_arch", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": LINUX_ABI, "library": "support", "linkage": "static_archive"}}),
        json!({"op": "put_constant", "id": "c1", "name": "fixture_arch.level",
               "type": "I64", "value": "2"}),
    ]);
    let archive_hash = archive.tables["imports"].keys().next().unwrap().clone();
    let archive_row = archive.tables["imports"].get(&archive_hash).unwrap().clone();
    publish_fixture(&mut server, archive);
    // A system_library provider becomes the policy its witness states: a
    // static witness maps to static_library_only, never to a shared policy.
    let system = author_fixture(&mut server, "fixture_sys_static", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": MACOS_ABI, "library": "System", "linkage": "system_library"}}),
        json!({"op": "put_constant", "id": "c1", "name": "fixture_sys_static.level",
               "type": "I64", "value": "3"}),
    ]);
    let system_hash = system.tables["imports"].keys().next().unwrap().clone();
    publish_fixture(&mut server, system);
    seal_fixture(&server);
    drop(server);

    let witness = json!({
        "import_hash": system_hash,
        "linkage": "static",
        "source_digest": "cd".repeat(32),
        "witness": "provider metadata records the linked System archive",
    });
    let evidence = json!({
        "kind": EVIDENCE_KIND,
        "system_linkages": [witness],
        "abi_proofs": [],
    });
    let report = Server::migrate_unified_copy(directory.path(), Some(&evidence), None).unwrap();
    assert_eq!(report["converted"].as_array().unwrap().len(), 2, "{report}");
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    for name in ["fixture_arch", "fixture_sys_static"] {
        let program = reopened
            .state
            .snapshots
            .values()
            .find(|program| program.name == name && program.unified)
            .unwrap_or_else(|| panic!("the {name} conversion is missing"));
        let imports =
            llmlang_spg::unified_imports::from_rows(&program.tables["imports"], true).unwrap();
        assert_eq!(imports.len(), 1, "{imports:?}");
        // IM-3: the conversion produces only native_package,
        // static_library_only and shared_library_only; no *_first fallback
        // policy ever appears.
        assert!(imports.iter().all(|row| matches!(
            row.kind,
            llmlang_spg::unified_imports::ImportType::NativePackage
                | llmlang_spg::unified_imports::ImportType::StaticLibraryOnly
                | llmlang_spg::unified_imports::ImportType::SharedLibraryOnly
        )));
        // The original linkage policy is unchanged: a historical static
        // archive stays static, and the system_library import follows its
        // static witness instead of a shared default.
        let row = &imports[0];
        assert_eq!(row.kind, llmlang_spg::unified_imports::ImportType::StaticLibraryOnly);
        assert_eq!(row.version, None);
        assert!(row.key().ends_with(":static_library_only"), "{}", row.key());
    }
    // MP-3: the static_archive policy names its historical provider row as
    // the source; the witness-mapped policy names the witness record.
    let mapping: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
    let records = mapping["packages"].as_array().unwrap();
    let archive_record = records
        .iter()
        .find(|record| record["package"] == "fixture_arch")
        .unwrap();
    assert_eq!(archive_record["imports"][0]["old_kind"], "import_hash");
    assert_eq!(archive_record["imports"][0]["new_key"], "support:static_library_only");
    assert_eq!(
        archive_record["imports"][0]["source"],
        json!(format!("{:x}", Sha256::digest(serde_json::to_vec(&archive_row).unwrap())))
    );
    let system_record = records
        .iter()
        .find(|record| record["package"] == "fixture_sys_static")
        .unwrap();
    assert_eq!(system_record["imports"][0]["old_kind"], "import_hash");
    assert_eq!(system_record["imports"][0]["new_key"], "System:static_library_only");
    assert_eq!(system_record["imports"][0]["source"], witness_digest(&witness));
}

#[test]
fn a_refused_body_publishes_no_converted_imports() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // The IMPORTS conversion completes at S5; the source body refuses at S7.
    // The package is one unit: a body refusal publishes nothing, and the
    // staged swap leaves the directory exactly as it was.
    let package = author_fixture(&mut server, "fixture_mixed", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": LINUX_ABI, "library": "support", "linkage": "static_archive"}}),
        json!({"op": "put_function", "id": "half", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
        json!({"op": "put_function", "id": "plain_data", "signature": "() -> U8",
               "canonical_body": "{ let count = 7u8; return count; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].iter().find(|(_, row)| row["canonical_body"] == "{ return a; }")
        .unwrap().0.clone();
    let (program, rebodied_impl) =
        rebody_fixture(package, &old_impl, "{ return 1.0; }".to_owned(), ("", ""));
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    let package_files = digest_tree(&directory.path().join("packages"));
    drop(server);
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!(
            "function {rebodied_impl} uses the stored source body (scalar body line 1, column 10: \
             expected a scalar literal), which the canonical AST does not admit"
        ),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
    assert_eq!(digest_tree(&directory.path().join("packages")), package_files);
}

#[test]
fn a_body_outside_the_projection_refuses_with_its_construct() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_fn", &[], &[
        json!({"op": "put_function", "id": "half", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    let (program, rebodied_impl) =
        rebody_fixture(package, &old_impl, "{ return 1.0; }".to_owned(), ("", ""));
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // RF-32 (BD-5): the float literal is outside the projection's scalar
    // surface. The construct refuses the whole package fail-closed — no
    // partial conversion, no opaque fallback node and no lowering bridge.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!(
            "function {rebodied_impl} uses the stored source body (scalar body line 1, column 10: \
             expected a scalar literal), which the canonical AST does not admit"
        ),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
}

/// The local source-body fixture (plan item 112): one contract, one
/// interface binding, four local source bodies — an arithmetic wrapper, a
/// fail-slot wrapper, an unsigned wrapper and a scoped wrapper — with the
/// entry point on the scoped function. The fail spelling is authorable only
/// in the builtin package, so the fixture carries its name.
fn bodies_fixture(directory: &Path) -> (String, BTreeMap<String, String>, String) {
    let mut server = Server::open_with_store(directory, StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "builtin", &[], &[
        json!({"op": "put_interface", "id": "api", "name": "builtin.api",
               "public_contract": {"local": "plain"}}),
        json!({"op": "put_function", "id": "double", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a + a; }",
               "provided_contract": {"local": "plain"}}),
        json!({"op": "put_function", "id": "guarded", "signature": "(value: I64) -> I64",
               "canonical_body": "{ if value == 0 { return builtin__fail(\"DivisionByZero\"); } return value; }",
               "provided_contract": {"local": "plain"}}),
        json!({"op": "put_function", "id": "octet", "signature": "(value: U8) -> U8",
               "canonical_body": "{ return value; }",
               "provided_contract": {"local": "plain"}}),
        json!({"op": "put_function", "id": "scoped", "signature": "() -> I32",
               "arch": "x86_64", "os": "linux",
               "canonical_body": "{ return 0i32; }",
               "provided_contract": {"local": "plain"}}),
        json!({"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "double"},
               "expected_implementation": null, "arch": "", "os": ""}),
        json!({"op": "put_export", "interface": {"local": "api"},
               "declaration": {"abi": LINUX_ABI, "symbol": "llmlang_c_fixture"}}),
    ]);
    let row_of = |body: &str| {
        package
            .tables["functions"]
            .iter()
            .find(|(_, row)| row["canonical_body"].as_str() == Some(body))
            .map(|(key, _)| key.clone())
            .unwrap()
    };
    let old_impls: BTreeMap<String, String> = BTreeMap::from([
        ("double".to_owned(), row_of("{ return a + a; }")),
        ("guarded".to_owned(), row_of("{ if value == 0 { return builtin__fail(\"DivisionByZero\"); } return value; }")),
        ("octet".to_owned(), row_of("{ return value; }")),
        ("scoped".to_owned(), row_of("{ return 0i32; }")),
    ]);
    let scoped_old = old_impls["scoped"].clone();
    let mut program = package;
    program.selection.entry_point = Some(scoped_old.clone());
    let old_id = publish_fixture(&mut server, program);
    seal_fixture(&server);
    drop(server);
    (old_id, old_impls, scoped_old)
}

#[test]
fn converts_pin_free_scalars_to_named_text_with_the_same_semantic_ast() {
    let directory = private_state_directory();
    let (old_id, old_impls, scoped_old) = bodies_fixture(directory.path());
    let double_old = old_impls["double"].clone();
    let guarded_old = old_impls["guarded"].clone();

    let original_path = directory.path().join("packages/builtin/1");
    let original_files = digest_tree(&original_path);
    assert!(!original_files.is_empty());
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let converted = report["converted"].as_array().unwrap();
    assert_eq!(converted.len(), 1, "{report}");
    let new_id = unified_key(converted[0].as_str().unwrap());

    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // Additive coexistence: the historical snapshot keeps its identity beside
    // the unified one.
    assert!(reopened.state.snapshots.contains_key(&old_id));
    let historical = &reopened.state.snapshots[&old_id];
    let program = &reopened.state.snapshots[&new_id];
    assert!(program.unified, "{new_id}");
    assert_eq!(program.selection.binding_version, None);
    assert!(program.selection.publication_projection);
    assert!(llmlang_spg::unified_table_layout(&program.tables));

    // The unified Protobuf reader reconstructs the same logical bodies
    // from their named source, and the historical package remains intact.
    let functions = &program.tables["functions"];
    assert_eq!(functions.len(), 4, "{functions:?}");
    for (key, row) in functions {
        assert_eq!(row["named_text"]["version"], 1, "{key}");
        assert_eq!(row["canonical_body"]["encoding_version"], json!(1));
        assert!(row["canonical_body"].get("foreign").is_none());
        let stored = llmlang_spg::semantic_identity::SemanticFunction::from_row(key, row).unwrap();
        assert_eq!(stored.body_hash, row["body_hash"]);
    }
    let package_path = reopened.package_path(program).unwrap();
    let (loaded, loaded_id) = Server::load_snapshot(&package_path).unwrap();
    assert_eq!(loaded_id, new_id);
    assert_eq!(loaded.tables["functions"], *functions);
    let resaved = directory.path().join("scalar-roundtrip");
    llmlang_spg::save(&resaved, &loaded.package(), SaveOptions { write_text_dump: false }).unwrap();
    assert_eq!(fs::read(package_path.join("functions.dump")).unwrap(),
        fs::read(resaved.join("functions.dump")).unwrap());
    assert_eq!(digest_tree(&original_path), original_files);
    // The projected arithmetic body: the scalar surface of the row's own
    // signature.
    let double_new = &functions[&mapping_impl(directory.path(), &double_old)];
    assert_eq!(double_new["canonical_body"]["body"]["parameters"], json!(["i32"]));
    assert_eq!(double_new["canonical_body"]["body"]["result"], json!("i32"));
    assert_eq!(double_new["named_text"]["text"], "{ return (a + a); }");
    let expected = json!({"encoding_version": 1, "body": {
        "parameters": ["i32"], "result": "i32", "statements": [
            {"kind": "return", "value": {"kind": "checked_arithmetic", "operator": "add",
                "left": {"kind": "binding", "id": 0}, "right": {"kind": "binding", "id": 0}}},
        ],
    }});
    assert_eq!(double_new["canonical_body"], expected);
    let digest = |domain: &str, preimage: &Value| {
        let mut hash = Sha256::new();
        hash.update(domain.as_bytes());
        hash.update([0]);
        hash.update(serde_json::to_vec(preimage).unwrap());
        format!("{:x}", hash.finalize())
    };
    let expected_body = digest("llmlang-semantic-ast/v1", &expected);
    assert_eq!(double_new["body_hash"], expected_body);
    assert_eq!(double_new["impl_hash"], digest("llmlang-implementation/v2", &json!({
        "function_signature_hash": double_new["function_signature_hash"],
        "body_hash": expected_body,
        "provided_contract_hash": double_new["provided_contract_hash"],
    })));
    let old = &historical.tables["functions"][&double_old];
    let old_body = scalar_source::lower(old["canonical_body"].as_str().unwrap(), EDITION).unwrap();
    let new_body = unified_source::scalar_ir(&loaded.package(), double_new).unwrap();
    let evaluate = |body: &Value, a| {
        let input = json!({"schema": "llmlang-spg/v1", "functions": {"double": {
            "params": [["a", "i32"]], "result": "i32", "body": body,
        }}});
        crate::scalar_replay::evaluate(&input, "double",
            json!({"a": a}).as_object().unwrap(), |_, _, _| unreachable!("pure scalar fixture"))
            .unwrap_or_else(|error| panic!("{}", error.diagnostic()))
    };
    for a in [i32::MIN, i32::MIN / 2, -17, 0, 21, i32::MAX / 2, i32::MAX] {
        let expected = match a.checked_add(a) {
            Some(value) => json!({"value": value, "error": null}),
            None => json!({"value": null, "error": "ArithmeticOverflow"}),
        };
        assert_eq!(evaluate(&old_body, a), expected);
        assert_eq!(evaluate(&new_body, a), expected);
    }
    // The fail slot survives the projection: the converted guarded body
    // carries the recorded error label.
    let guarded_new = &functions[&mapping_impl(directory.path(), &guarded_old)];
    let body = guarded_new["canonical_body"]["body"].to_string();
    assert!(body.contains("\"fail\"") && body.contains("DivisionByZero"), "{body}");

    // BD-7: the signature and provided contract identities are kept.
    let old_signatures: Vec<&Value> = historical.tables["functions"]
        .values()
        .map(|row| &row["function_signature_hash"])
        .collect();
    let new_signatures: Vec<&Value> = functions
        .values()
        .map(|row| &row["function_signature_hash"])
        .collect();
    assert_eq!(old_signatures.len(), new_signatures.len());
    for signature in &old_signatures {
        assert!(new_signatures.contains(signature), "{signature}");
    }
    let old_contracts: Vec<&Value> = historical.tables["functions"]
        .values()
        .map(|row| &row["provided_contract_hash"])
        .collect();
    for contract in &old_contracts {
        assert!(functions.values().any(|row| &row["provided_contract_hash"] == *contract));
    }

    // ID-4 (RF-42): no unified table carries an old ImplHash of the package.
    let identities = old_impls.values()
        .map(|old| (old.clone(), mapping_impl(directory.path(), old))).collect();
    check_mapped_references(&program.tables, &identities).unwrap();
    let mut stale = program.tables.clone();
    stale.get_mut("functions").unwrap().values_mut().next().unwrap()["canonical_body"] =
        json!({"body":[{"callee_impl_hash":double_old}]});
    assert_eq!(check_mapped_references(&stale, &identities).unwrap_err().message,
        format!("historical identity {double_old} is retained in functions"));

    // BD-6: the recorded target scope is copied verbatim; the scoped
    // function stays scoped.
    let scoped_new = &functions[&mapping_impl(directory.path(), &scoped_old)];
    assert_eq!(
        (scoped_new["arch"].as_str(), scoped_new["os"].as_str()),
        (Some("x86_64"), Some("linux"))
    );

    // ID-3: every reference to an old ImplHash is replaced through the
    // mapping — the binding implementation and the entry point.
    assert_eq!(
        program.tables["bindings"].values().next().unwrap()["impl_hash"],
        json!(mapping_impl(directory.path(), &double_old))
    );
    assert_eq!(
        program.selection.entry_point.as_deref(),
        Some(mapping_impl(directory.path(), &scoped_old).as_str())
    );

    // The re-derived selection carries the mapped identities transitively
    // (ID-3, ID-7, MS-4): the manifest roots name the converted
    // implementations beside the mapped interface identity, the export row
    // carries the recomputed VersionHash, and these pin-free bodies derive
    // an empty obligation set.
    let version_hash = Server::unified_version_hash(program).unwrap().to_owned();
    let manifest: llmlang_spg::selected_manifest::SelectedManifest =
        serde_json::from_value(
            program.tables["versions"][&version_hash]["selected_manifest"].clone(),
        )
        .unwrap();
    assert_eq!(manifest.bindings.len(), 1, "{manifest:?}");
    assert_eq!(
        manifest.bindings[0].impl_hash,
        mapping_impl(directory.path(), &double_old)
    );
    assert_eq!(manifest.implementations.len(), 2, "{manifest:?}");
    for old in [&double_old, &scoped_old] {
        assert!(
            manifest.implementations.contains(&mapping_impl(directory.path(), old)),
            "the mapped implementation of {old} is not a selection member"
        );
    }
    let exports = &program.tables["exports"];
    assert_eq!(exports.len(), 1, "{exports:?}");
    let export = exports.values().next().unwrap();
    assert_eq!(export["version_hash"], json!(version_hash));
    assert!(exports.contains_key(&format!(
        "{version_hash}:{}",
        manifest.bindings[0].interface_hash
    )));
    assert_eq!(program.tables["verification_obligations"].len(), 0);

    // MP-1: the mapping records every converted body with both identities
    // and the new BodyHash, and every replaced binding reference with both
    // identities.
    let mapping: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
    let records = mapping["packages"][0]["functions"].as_array().unwrap();
    assert_eq!(records.len(), 4);
    for record in records {
        let new_impl = record["new_impl_hash"].as_str().unwrap();
        let row = &functions[new_impl];
        assert_eq!(record["new_body_hash"], row["body_hash"]);
        assert!(old_impls.values().any(|old| record["old_impl_hash"] == json!(old)));
    }
    let binding_records = mapping["packages"][0]["bindings"].as_array().unwrap();
    assert_eq!(binding_records.len(), 1);
    assert_eq!(binding_records[0]["old_impl_hash"], json!(double_old));
    assert_eq!(
        binding_records[0]["new_impl_hash"],
        json!(mapping_impl(directory.path(), &double_old))
    );
    assert_eq!(binding_records[0]["interface_hash"], manifest.bindings[0].interface_hash);
}

/// The new ImplHash of one converted body, read from the mapping document.
fn mapping_impl(directory: &Path, old_impl: &str) -> String {
    let mapping: Value = read_object(&directory.join(MAPPING_FILE)).unwrap();
    mapping["packages"][0]["functions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|record| record["old_impl_hash"] == json!(old_impl))
        .unwrap()["new_impl_hash"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn equal_body_inputs_produce_byte_identical_conversions() {
    // Criterion: the conversion of one and the same body is identical for
    // equal inputs — two independent state directories convert the same
    // bodies to byte-identical unified publications, so the BodyHash of every
    // projected body is byte-identical across runs (INV-4, DT-4).
    let first_dir = private_state_directory();
    let second_dir = private_state_directory();
    for directory in [first_dir.path(), second_dir.path()] {
        bodies_fixture(directory);
        Server::migrate_unified_copy(directory, None, None).unwrap();
    }
    assert_eq!(
        fs::read(first_dir.path().join("state.pb")).unwrap(),
        fs::read(second_dir.path().join("state.pb")).unwrap()
    );
    assert_eq!(
        fs::read(first_dir.path().join(MAPPING_FILE)).unwrap(),
        fs::read(second_dir.path().join(MAPPING_FILE)).unwrap()
    );
    assert_eq!(
        digest_tree(&first_dir.path().join("packages")),
        digest_tree(&second_dir.path().join("packages"))
    );
}

#[test]
fn an_unresolved_direct_call_refuses_the_conversion() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_unresolved", &[], &[
        json!({"op": "put_function", "id": "caller", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    let bogus = "e".repeat(64);
    let (program, _) = rebody_fixture(
        package,
        &old_impl,
        format!(r#"{{ return call("{bogus}", "{}", a); }}"#, "c".repeat(64)),
        ("", ""),
    );
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // RF-34 (BD-4): the pin names no converted callee.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, format!("unresolved legacy exact call {bogus}"), "{error}");
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn a_stored_identity_that_does_not_re_derive_refuses() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_rehash", &[], &[
        json!({"op": "put_function", "id": "half", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    // The archive shape a corrupted catalog carries: the row survives under
    // a key its own body does not derive.
    let bogus = "f".repeat(64);
    let mut program = package;
    {
        let functions = program.tables.get_mut("functions").unwrap();
        let mut row = functions.remove(&old_impl).unwrap();
        row["impl_hash"] = json!(bogus);
        functions.insert(bogus.clone(), row);
    }
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // RF-35 (BD-1): the stored impl_hash is recomputed under the historical
    // formula before anything is converted.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "legacy function implementation hash mismatch", "{error}");
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn an_unresolved_signature_or_contract_refuses() {
    // RF-36 (BD-7): the signature hash and the provided contract hash are
    // kept and must resolve.
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_orphan_sig", &[], &[
        json!({"op": "put_function", "id": "half", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    let signature_hash = package.tables["functions"][&old_impl]["function_signature_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut program = package;
    program
        .tables
        .get_mut("function_signatures")
        .unwrap()
        .remove(&signature_hash);
    publish_crafted_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!("function_signature_hash {signature_hash} resolves to no row"),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);

    // The provided contract column.
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_orphan_contract", &[], &[
        json!({"op": "put_function", "id": "half", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    let contract = package.tables["functions"][&old_impl]["provided_contract_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut program = package;
    program.tables.get_mut("contracts").unwrap().remove(&contract);
    publish_crafted_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!("provided_contract_hash {contract} resolves to no row"),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn an_unregistered_target_scope_refuses_the_state() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_scope", &[], &[
        json!({"op": "put_function", "id": "half", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    // The archive shape a corrupted catalog carries: the row re-derives its
    // historical identity over an unregistered scope, so BD-1 would hold and
    // the unified row construction would refuse (BD-8, RF-37).
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    let (program, _) = rebody_fixture(
        package,
        &old_impl,
        "{ return a; }".to_owned(),
        ("mips", "bogus"),
    );
    let (key, row) = program.tables["functions"].iter().next().unwrap();
    let view = program.package();
    let error = convert_local_source_body(
        &program.manifest, &view, &RunCatalog::default(), &IdentityMap::new(),
        &view, &mut program.tables.clone(), key, row, &[],
    ).unwrap_err();
    assert_eq!(error.message, "invalid implementation target scope");
    publish_crafted_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // Defense in depth: the state layout check refuses any function row
    // whose target scope does not re-derive as a registered target, so the
    // migration never sees the row. RF-37 stays the defensive gate of the
    // conversion itself (BD-8); its precondition is already refused here.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "server state requires migration to SPG v11", "{error}");
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn identical_converted_payloads_collapse_into_one_implementation() {
    let convert = |reverse: bool| {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
        let sources = [
            ("first", "{ let x = a; return x; }"),
            ("second", "{ let y = a; return y; }"),
            ("addition", "{ let z = a + a; return z; }"),
            ("subtraction", "{ let z = a - a; return z; }"),
        ];
        let mut operations = sources.map(|(id, body)| {
            json!({"op": "put_function", "id": id, "signature": "(a: I64) -> I64",
                   "canonical_body": body, "provided_contract": {"local": "plain"}})
        });
        if reverse {
            operations.reverse();
        }
        let package = author_fixture(&mut server, "fixture_collapse", &[], &operations);
        let pins = sources.map(|(_, body)| package.tables["functions"].iter()
            .find(|(_, row)| row["canonical_body"] == body).unwrap().0.clone());
        let old_id = publish_fixture(&mut server, package);
        seal_fixture(&server);
        let original = directory.path().join("packages/fixture_collapse/1");
        let files = digest_tree(&original);
        drop(server);
        let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
        let new_id = unified_key(report["converted"][0].as_str().unwrap());
        let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
        let functions = &reopened.state.snapshots[&new_id].tables["functions"];
        let common = mapping_impl(directory.path(), &pins[0]);
        let addition = mapping_impl(directory.path(), &pins[2]);
        let subtraction = mapping_impl(directory.path(), &pins[3]);
        assert_eq!(common, mapping_impl(directory.path(), &pins[1]));
        assert_ne!(addition, subtraction);
        assert_eq!(functions.len(), 3);
        let retained = if pins[0] < pins[1] { sources[0].1 } else { sources[1].1 };
        assert_eq!(functions[&common]["named_text"]["text"], retained);
        for control in [&addition, &subtraction] {
            assert_eq!(functions[control]["named_text"]["version"], 1);
            assert_ne!(functions[&common]["body_hash"], functions[control]["body_hash"]);
        }
        let expected = BTreeMap::from([
            (pins[0].clone(), sources[0].1),
            (pins[1].clone(), sources[1].1),
        ]);
        let conflicts = &report["named_text_conflicts"];
        assert_eq!(conflicts, &json!({old_id: {(common.as_str()): expected}}));
        let mapping: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
        assert!(mapping["packages"][0].get("named_text_conflicts").is_none());
        assert_eq!(mapping["packages"][0]["functions"].as_array().unwrap().len(), 4);
        assert_eq!(digest_tree(&original), files);
        (conflicts.clone(), addition, subtraction)
    };
    let forward = convert(false);
    assert_eq!(forward, convert(true));
    println!("{}", serde_json::to_string_pretty(&forward.0).unwrap());
}

#[test]
fn a_local_direct_call_pin_maps_to_the_converted_callee() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_pin", &[], &[
        json!({"op": "put_function", "id": "callee", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
        json!({"op": "put_function", "id": "caller", "signature": "(a: I32) -> I32",
               "canonical_body": "{ let b = a; return b; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let callee_old = package
        .tables["functions"]
        .iter()
        .find(|(_, row)| row["canonical_body"] == json!("{ return a; }"))
        .map(|(key, _)| key.clone())
        .unwrap();
    let caller_old = package
        .tables["functions"]
        .iter()
        .find(|(_, row)| row["canonical_body"] != json!("{ return a; }"))
        .map(|(key, _)| key.clone())
        .unwrap();
    let contract = package.tables["functions"][&callee_old]["provided_contract_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    let (program, _) = rebody_fixture(
        package,
        &caller_old,
        format!(r#"{{ return call("{callee_old}", "{contract}", a); }}"#),
        ("", ""),
    );
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // BD-4 (OR-7): the pin maps to the converted callee, the exact catalog
    // resolves the mapped pin against the converted row and the projected
    // body derives its call obligation. Empty contracts produce no formal
    // check, so the recorder cannot discharge that obligation (RF-48).
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(
        error.message.starts_with("mandatory obligation ") && error.message.ends_with(" is UNVERIFIED"),
        "{error}"
    );
    assert!(!error.message.contains("unresolved legacy exact call"), "{error}");
    assert!(!error.message.contains("no migration mapping"), "{error}");
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn a_cross_package_pin_maps_to_the_converted_provider() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let provider = author_fixture(&mut server, "fixture_pin_provider", &[], &[
        json!({"op": "put_function", "id": "work", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let callee_old = provider.tables["functions"].keys().next().unwrap().clone();
    let contract = provider.tables["functions"][&callee_old]["provided_contract_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    let provider_id = publish_fixture(&mut server, provider);
    let consumer = author_fixture(&mut server, "fixture_pin_consumer", &[("fixture_pin_provider", "1")], &[
        json!({"op": "put_function", "id": "caller", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let caller_old = consumer.tables["functions"].keys().next().unwrap().clone();
    let (program, _) = rebody_fixture(
        consumer,
        &caller_old,
        format!(r#"{{ return call("{callee_old}", "{contract}", a); }}"#),
        ("", ""),
    );
    let consumer_id = publish_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    assert_ne!(provider_id, consumer_id);
    // BD-4 (OR-2, OR-4): the provider converts before its importer and its
    // mapped ImplHash feeds the importer's pin through the run catalog — an
    // unmapped pin would refuse with the RF-34 diagnostic naming the old
    // identity. The unified publication view is the caller's own rows (MS-2),
    // so the mapped cross-package pin refuses fail-closed at that profile
    // boundary: the projection machinery maps it, and no unified publication
    // admits a cross-package direct-call pin.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(
        error.message.starts_with("converted function ")
            && error.message.contains(" pins the provider implementation ")
            && error.message.ends_with(
                ", which the own publication view does not resolve: the unified profile admits no cross-package direct-call publication",
            ),
        "{error}"
    );
    assert!(!error.message.contains("unresolved legacy exact call"), "{error}");
    assert!(!error.message.contains(callee_old.as_str()), "{error}");
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn a_self_pinning_function_refuses_with_its_chain() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let contract = author_fixture(&mut server, "fixture_pin", &[], &[
        json!({"op": "put_function", "id": "main", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let impl_hash = contract.tables["functions"].keys().next().unwrap().clone();
    // The archive shape a pin cycle is reconstructed from: the caller pins
    // its own historical identity.
    let mut program = contract;
    let row = program.tables.get_mut("functions").unwrap().get_mut(&impl_hash).unwrap();
    row["canonical_body"] = json!(format!(
        r#"{{ return call("{impl_hash}", "{}"); }}"#,
        "c".repeat(64)
    ));
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // RF-33: the local direct-call pins form a cycle; the chain runs from the
    // repeated function to its repetition.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!("cycle among legacy exact calls: {impl_hash} calls {impl_hash}")
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn an_inline_c_import_materializes_into_a_unified_foreign_declaration() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_c", &[], &[
        json!({"op": "put_function", "id": "reader", "signature": "(a: I32) -> I32",
               "arch": "x86_64", "os": "linux",
               "c_import": {"abi": LINUX_ABI, "symbol": "read", "linkage": "static_archive",
                            "library": "support"},
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    let old_signature = package.tables["functions"][&old_impl]["function_signature_hash"].clone();
    let old_contract = package.tables["functions"][&old_impl]["provided_contract_hash"].clone();
    // The V15 archive stores the C import as a row column, not as a foreign
    // body; the provider row supplies the record the column carries.
    let mut program = package;
    let provider = program.tables["imports"].values().next().unwrap().clone();
    program.tables.remove("imports");
    let row = program.tables.get_mut("functions").unwrap().get_mut(&old_impl).unwrap();
    let symbol = row["canonical_body"]["foreign"]["symbol"].as_str().unwrap().to_owned();
    let fields = row.as_object_mut().unwrap();
    fields.remove("canonical_body");
    fields.insert(
        "c_import".into(),
        json!({
            "abi": provider["provider"]["abi"],
            "symbol": symbol,
            "linkage": provider["provider"]["linkage"],
            "library": provider["provider"]["library"],
        }),
    );
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    drop(server);
    // IM-6 materializes the lossless baseline form; the FG-4 proof classifies
    // the recorded signature through the 051-052 model and the declaration
    // converts into the unified canonical foreign envelope under the
    // re-derived ADR-074 identity.
    let report = Server::migrate_unified_copy(directory.path(), Some(&linux_evidence()), None).unwrap();
    let new_id = unified_key(report["converted"][0].as_str().unwrap());
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let program = &reopened.state.snapshots[&new_id];
    assert!(program.unified);
    let functions = &program.tables["functions"];
    assert_eq!(functions.len(), 1, "{functions:?}");
    // ID-4: no unified table carries the old ImplHash of the same package.
    assert!(!functions.contains_key(&old_impl));
    let (new_impl, row) = functions.iter().next().unwrap();
    assert_ne!(new_impl, &old_impl);
    // FG-5: the unified canonical foreign envelope (U-FN-1, U-FN-10), with
    // the materialized static-library policy and the proved C convention.
    assert_eq!(row["canonical_body"], json!({
        "encoding_version": 1,
        "foreign": {"library": "support", "type": "static_library_only",
                    "symbol": "read", "callingConvention": "C"},
    }));
    // BD-6/BD-7: the signature hash, the provided contract and the exact
    // target scope are kept.
    assert_eq!(row["function_signature_hash"], old_signature);
    assert_eq!(row["provided_contract_hash"], old_contract);
    assert_eq!((row["arch"].as_str(), row["os"].as_str()), (Some("x86_64"), Some("linux")));
    let imports = llmlang_spg::unified_imports::from_rows(&program.tables["imports"], true).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].library, "support");
    assert_eq!(imports[0].kind, llmlang_spg::unified_imports::ImportType::StaticLibraryOnly);
    let declaration =
        llmlang_spg::unified_imports::ForeignDeclaration::from_body(&row["canonical_body"]).unwrap();
    assert_eq!(declaration.resolve(&imports).unwrap().kind, imports[0].kind);
    // MP-1: the mapping records the old and new identities and the new
    // BodyHash of every converted declaration.
    let mapping: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
    let record = &mapping["packages"][0]["functions"][0];
    assert_eq!(record["old_impl_hash"], old_impl);
    // This provider had no historical IMPORTS row. Retain the function
    // key that introduced it even when several functions share a slot.
    let package = &mapping["packages"][0];
    assert_eq!(package["row_keys"]["inline_imports"][&old_impl], provider["import_hash"]);
    assert_eq!(package["imports"][0]["old_key"], provider["import_hash"]);
    assert_eq!(package["imports"][0]["new_key"], imports[0].key());
    assert_eq!(record["new_impl_hash"], new_impl.as_str());
    assert_eq!(record["new_body_hash"], row["body_hash"]);
    assert_eq!(record["symbol"], "read");
    assert_eq!(record["library"], "support");
    assert_eq!(record["type"], "static_library_only");
}

#[test]
fn v15_inline_c_import_maps_the_witness_policy_and_converts_its_recorded_abi() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_c_sys", &[], &[
        json!({"op": "put_contract", "id": "foreign_call", "rules": [
            {"kind": "foreign_abi", "predicate": {"variadic_after": 2}},
        ]}),
        json!({"op": "put_function", "id": "reader", "signature": "unsafe (fd: I32, cmd: I32, arg: I32) -> I32",
               "arch": "aarch64", "os": "macos",
               "c_import": {"abi": MACOS_ABI, "symbol": "open", "linkage": "system_library",
                            "library": "System"},
               "provided_contract": {"local": "foreign_call"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    // The V15 archive stores the C import as a row column, not as a foreign
    // body; the provider row supplies the record the column carries.
    let mut program = package;
    let provider = program.tables["imports"].values().next().unwrap().clone();
    program.tables.remove("imports");
    let c_import_value = {
        let row = program.tables.get_mut("functions").unwrap().get_mut(&old_impl).unwrap();
        let symbol = row["canonical_body"]["foreign"]["symbol"].as_str().unwrap().to_owned();
        let value = json!({
            "abi": provider["provider"]["abi"],
            "symbol": symbol,
            "linkage": provider["provider"]["linkage"],
            "library": provider["provider"]["library"],
        });
        let fields = row.as_object_mut().unwrap();
        fields.remove("canonical_body");
        fields.insert("c_import".into(), value.clone());
        value
    };
    // EV-2 and EV-5: the witness names the storage identity of the inline
    // V15 provider — the identity the IM-6 materialization stages the row
    // under.
    let import: llmlang_spg::CImport = serde_json::from_value(c_import_value).unwrap();
    let identity = c_import_identity(&program, &import).unwrap();
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    drop(server);

    let witness = json!({
        "import_hash": identity,
        "linkage": "shared",
        "source_digest": "ab".repeat(32),
        "witness": "the macOS SDK ships libSystem as a shared library",
    });
    let evidence = json!({
        "kind": EVIDENCE_KIND,
        "system_linkages": [witness],
        "abi_proofs": [abi_proof(MACOS_ABI)],
    });
    // The evidence is consumed through the materialized identity: the run
    // passes the RF-07 scope match and the RF-20 linkage gate, materializes
    // the inline import (IM-6) and maps its policy (IM-5) — the S5 IMPORTS
    // conversion completes before S7, whose FG-4 gate classifies the
    // recorded signature with the explicit foreign ABI attributes (owner
    // decision of 2026-12-15), so the declaration converts with its
    // recorded rules carried in the immutable CONTRACT_RULES table.
    let report = Server::migrate_unified_copy(directory.path(), Some(&evidence), None).unwrap();
    let new_id = unified_key(report["converted"][0].as_str().unwrap());
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let program = &reopened.state.snapshots[&new_id];
    let imports = llmlang_spg::unified_imports::from_rows(&program.tables["imports"], true).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].kind, llmlang_spg::unified_imports::ImportType::SharedLibraryOnly);
    let row = program.tables["functions"].values().next().unwrap();
    assert_eq!(row["canonical_body"], json!({
        "encoding_version": 1,
        "foreign": {"library": "System", "type": "shared_library_only",
                    "symbol": "open", "callingConvention": "C"},
    }));
    let provided = row["provided_contract_hash"].as_str().unwrap();
    let (_, call_abi) =
        foreign_contract_rules(&program.tables["contract_rules"], provided).unwrap();
    assert_eq!(call_abi.map(|abi| abi.variadic_after), Some(Some(2)));
}

#[test]
fn a_foreign_declaration_migrates_on_the_proved_abi_compatibility() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_foreign", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": LINUX_ABI, "library": "support", "linkage": "static_archive"}}),
        json!({"op": "put_function", "id": "worker", "signature": "(value: I64) -> I64",
               "arch": "x86_64", "os": "linux",
               "canonical_body": {"foreign": {"import": {"local": "imp"}, "symbol": "work"}},
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    let old_signature = package.tables["functions"][&old_impl]["function_signature_hash"].clone();
    // The entry point is one implementation before and after the conversion
    // mapping (ID-3).
    let mut program = package;
    program.selection.entry_point = Some(old_impl.clone());
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    drop(server);
    // A computed classification alone is not the required evidence.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, format!("no ABI proof for {LINUX_ABI}: callingConvention cannot be derived"));
    assert!(!directory.path().join(MAPPING_FILE).exists());
    // FG-4 (D-4): the proof classifies the recorded signature on the
    // historical provider ABI with the exact inputs the unified build
    // re-derives, so callingConvention=C is lossless and the declaration
    // converts.
    let report = Server::migrate_unified_copy(directory.path(), Some(&linux_evidence()), None).unwrap();
    let new_id = unified_key(report["converted"][0].as_str().unwrap());
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let program = &reopened.state.snapshots[&new_id];
    let functions = &program.tables["functions"];
    assert_eq!(functions.len(), 1, "{functions:?}");
    let (new_impl, row) = functions.iter().next().unwrap();
    assert_eq!(row["canonical_body"], json!({
        "encoding_version": 1,
        "foreign": {"library": "support", "type": "static_library_only",
                    "symbol": "work", "callingConvention": "C"},
    }));
    assert_eq!(row["function_signature_hash"], old_signature);
    assert_eq!(program.selection.entry_point.as_deref(), Some(new_impl.as_str()));
    // The converted row re-derives through the production identity
    // admission (BD-8, U-FN-2..U-FN-4): the stored row is a SemanticFunction.
    let stored = llmlang_spg::semantic_identity::SemanticFunction::from_row(new_impl, row).unwrap();
    assert_eq!(stored.body_hash, row["body_hash"]);
}

#[test]
fn a_system_foreign_declaration_migrates_through_its_witness_policy() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_mac_foreign", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": MACOS_ABI, "library": "System", "linkage": "system_library"}}),
        json!({"op": "put_function", "id": "worker", "signature": "(value: I32) -> I32",
               "arch": "aarch64", "os": "macos",
               "canonical_body": {"foreign": {"import": {"local": "imp"}, "symbol": "work"}},
               "provided_contract": {"local": "plain"}}),
    ]);
    publish_fixture(&mut server, package);
    seal_fixture(&server);
    drop(server);
    let import_hash = server_import_hash(directory.path(), "fixture_mac_foreign");
    let witness = json!({
        "import_hash": import_hash,
        "linkage": "shared",
        "source_digest": "ab".repeat(32),
        "witness": "the macOS SDK ships libSystem as a shared library",
    });
    let evidence = json!({
        "kind": EVIDENCE_KIND,
        "system_linkages": [witness],
        "abi_proofs": [abi_proof(MACOS_ABI)],
    });
    // The proven shared linkage maps the slot policy (IM-5) and the FG-4
    // proof classifies the signature on macos-aarch64-c, so the declaration
    // converts into the shared_library_only envelope.
    let report = Server::migrate_unified_copy(directory.path(), Some(&evidence), None).unwrap();
    let new_id = unified_key(report["converted"][0].as_str().unwrap());
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let program = &reopened.state.snapshots[&new_id];
    let imports = llmlang_spg::unified_imports::from_rows(&program.tables["imports"], true).unwrap();
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].kind, llmlang_spg::unified_imports::ImportType::SharedLibraryOnly);
    let row = program.tables["functions"].values().next().unwrap();
    assert_eq!(row["canonical_body"], json!({
        "encoding_version": 1,
        "foreign": {"library": "System", "type": "shared_library_only",
                    "symbol": "work", "callingConvention": "C"},
    }));
}

#[test]
fn a_foreign_ownership_effect_migrates_with_its_recorded_rules() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_effect", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": MACOS_ABI, "library": "System", "linkage": "system_library"}}),
        json!({"op": "put_contract", "id": "ownership", "rules": [
            {"kind": "foreign_effect", "predicate": "close_descriptor"},
        ]}),
        json!({"op": "put_function", "id": "closer", "signature": "unsafe (fd: I32) -> I32",
               "arch": "aarch64", "os": "macos",
               "canonical_body": {"foreign": {"import": {"local": "imp"}, "symbol": "close"}},
               "provided_contract": {"local": "ownership"}}),
    ]);
    publish_fixture(&mut server, package);
    seal_fixture(&server);
    drop(server);
    // The ownership effect is recorded semantics of the historical lowering:
    // the unified admission validates it and the unified build consumes it
    // from the provided contract exactly like the historical path (owner
    // decision of 2026-12-15), so the declaration converts with the rules
    // carried in the immutable CONTRACT_RULES table (ID-6) and the mapping
    // record marks the transferred surface.
    let report = Server::migrate_unified_copy(
        directory.path(),
        Some(&json!({
            "kind": EVIDENCE_KIND,
            "system_linkages": [{
                "import_hash": server_import_hash(directory.path(), "fixture_effect"),
                "linkage": "shared",
                "source_digest": "ab".repeat(32),
                "witness": "the macOS SDK ships libSystem as a shared library",
            }],
            "abi_proofs": [abi_proof(MACOS_ABI)],
        })),
        None,
    )
    .unwrap();
    let new_id = unified_key(report["converted"][0].as_str().unwrap());
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let program = &reopened.state.snapshots[&new_id];
    let row = program.tables["functions"].values().next().unwrap();
    assert_eq!(row["canonical_body"], json!({
        "encoding_version": 1,
        "foreign": {"library": "System", "type": "shared_library_only",
                    "symbol": "close", "callingConvention": "C"},
    }));
    let provided = row["provided_contract_hash"].as_str().unwrap();
    let (effect, call_abi) =
        foreign_contract_rules(&program.tables["contract_rules"], provided).unwrap();
    assert_eq!(effect, Some(llmlang_spg::CImportEffect::CloseDescriptor));
    assert_eq!(call_abi, None);
    let mapping: Value = read_object(&reopened.root.join(MAPPING_FILE)).unwrap();
    let record = &mapping["packages"][0]["functions"][0];
    assert_eq!(record["foreign_effect"], json!("close_descriptor"), "{record}");
    assert!(record["foreign_abi"].is_null(), "{record}");
}

/// An incorrect recorded rule never reaches the migration through the
/// production paths: the historical authoring admission refuses an effect
/// that does not match its symbol, and the unified admission refuses the
/// same surface at authoring and publication
/// (`unified_foreign_declaration_admits_its_recorded_contract_rules`,
/// draft/src/server/lib.rs), while the build refuses the recorded surface
/// off its registered target
/// (`unified_foreign_declaration_consumes_its_recorded_rules`,
/// draft/src/server/unified_native.rs).

/// The provider import hash of one authored fixture package, read from the
/// sealed catalog.
fn server_import_hash(directory: &Path, name: &str) -> String {
    let server = Server::open_with_store(directory, StateStore::Json).unwrap();
    server
        .state
        .snapshots
        .values()
        .find(|program| program.name == name)
        .unwrap()
        .tables["imports"]
        .keys()
        .next()
        .unwrap()
        .clone()
}

#[test]
fn an_unresolvable_foreign_signature_refuses_the_conversion() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_orphan_sig", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": LINUX_ABI, "library": "support", "linkage": "static_archive"}}),
        json!({"op": "put_function", "id": "worker", "signature": "(value: I32) -> I32",
               "arch": "x86_64", "os": "linux",
               "canonical_body": {"foreign": {"import": {"local": "imp"}, "symbol": "work"}},
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    let signature_hash = package.tables["functions"][&old_impl]["function_signature_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    // The archive shape an incomplete catalog carries: the declaration
    // survives but its signature row does not. The conversion cannot derive
    // the convention from an incomplete signature and refuses (RF-30).
    let mut program = package;
    program.tables.get_mut("function_signatures").unwrap().remove(&signature_hash);
    publish_crafted_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!("function_signature_hash {signature_hash} resolves to no row"),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn a_signature_without_a_c_abi_representation_refuses_the_conversion() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // The helper authors the F80 signature the C ABI model refuses; the
    // historical admission never admits it for a foreign declaration, so the
    // archive that carries one is reconstructed by repointing the foreign
    // row at the helper's signature identity.
    let package = author_fixture(&mut server, "fixture_f80", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": LINUX_ABI, "library": "support", "linkage": "static_archive"}}),
        json!({"op": "put_function", "id": "worker", "signature": "(value: I32) -> I32",
               "arch": "x86_64", "os": "linux",
               "canonical_body": {"foreign": {"import": {"local": "imp"}, "symbol": "work"}},
               "provided_contract": {"local": "plain"}}),
        json!({"op": "put_function", "id": "helper", "signature": "(value: F80) -> I32",
               "canonical_body": "{ return 0; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].iter()
        .find(|(_, row)| row["canonical_body"].get("foreign").is_some())
        .map(|(key, _)| key.clone())
        .unwrap();
    let helper_impl = package.tables["functions"].iter()
        .find(|(_, row)| row["canonical_body"].is_string())
        .map(|(key, _)| key.clone())
        .unwrap();
    let f80_signature = package.tables["functions"][&helper_impl]["function_signature_hash"].clone();
    let mut program = package;
    {
        let functions = program.tables.get_mut("functions").unwrap();
        functions.remove(&helper_impl);
        let row = functions.get_mut(&old_impl).unwrap();
        row["function_signature_hash"] = f80_signature.clone();
    }
    publish_crafted_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // The signature classifies for the historical admission but carries no C
    // ABI representation under the 051-052 model, so the convention cannot
    // be derived and the conversion refuses (RF-30).
    let error = Server::migrate_unified_copy(directory.path(), Some(&linux_evidence()), None).unwrap_err();
    assert!(
        error.message.starts_with(
            &format!("no ABI proof for {LINUX_ABI}: callingConvention cannot be derived")
        ),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn a_missing_provider_refuses_the_foreign_declaration() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_orphan_provider", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": LINUX_ABI, "library": "support", "linkage": "static_archive"}}),
        json!({"op": "put_function", "id": "worker", "signature": "(value: I32) -> I32",
               "arch": "x86_64", "os": "linux",
               "canonical_body": {"foreign": {"import": {"local": "imp"}, "symbol": "work"}},
               "provided_contract": {"local": "plain"}}),
    ]);
    // The archive shape a truncated provider table carries: the declaration
    // survives but its provider row does not. The provider slot cannot be
    // migrated first (OR-2, OR-4), so the ABI the proof needs is unavailable
    // and the declaration refuses fail-closed.
    let mut program = package;
    program.tables.remove("imports");
    publish_crafted_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "missing historical provider", "{error}");
    assert_nothing_written(directory.path(), &state);
}

/// Compile one C static-archive fixture with the host toolchain. The
/// archive defines `symbol` as `int symbol(int value)` computing the authored
/// body (the same fixture shape the unified native build tests use).
fn static_archive_fixture(root: &Path, name: &str, symbol: &str, body: &str) -> PathBuf {
    let source = root.join(format!("{name}.c"));
    fs::write(&source, format!("int {symbol}(int value) {{ {body} }}\n")).unwrap();
    let object = root.join(format!("{name}.o"));
    let compiled = std::process::Command::new("cc")
        .args(["-std=c17", "-fPIC", "-c"])
        .arg(&source).arg("-o").arg(&object)
        .output().unwrap();
    assert!(compiled.status.success(), "{}", String::from_utf8_lossy(&compiled.stderr));
    let archive = root.join(format!("lib{name}.a"));
    let archived = std::process::Command::new("ar")
        .arg("rcs").arg(&archive).arg(&object)
        .output().unwrap();
    assert!(archived.status.success(), "{}", String::from_utf8_lossy(&archived.stderr));
    archive
}

/// Stage one archive under the state root's native-library directory of one
/// target: the production discovery location of the unified artifact
/// environment.
fn install_staged_archive(state: &Path, target: &str, archive: &Path) {
    let directory = state.join("native-libraries").join(target);
    fs::create_dir_all(&directory).unwrap();
    fs::copy(archive, directory.join(archive.file_name().unwrap())).unwrap();
}

#[test]
fn a_migrated_foreign_declaration_builds_through_the_production_resolver() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_migrated_native", &[], &[
        json!({"op": "put_import", "id": "imp", "provider": {
            "abi": LINUX_ABI, "library": "support", "linkage": "static_archive"}}),
        json!({"op": "put_function", "id": "foreign", "signature": "(value: I32) -> I32",
               "arch": "x86_64", "os": "linux",
               "canonical_body": {"foreign": {"import": {"local": "imp"}, "symbol": "llmlang_migrated_double"}},
               "provided_contract": {"local": "plain"}}),
        json!({"op": "put_interface", "id": "api", "name": "fixture_migrated_native.native",
               "public_contract": {"local": "plain"}}),
        json!({"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "foreign"},
               "expected_implementation": null, "arch": "x86_64", "os": "linux"}),
        json!({"op": "put_export", "interface": {"local": "api"},
               "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_migrated_double"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    publish_fixture(&mut server, package);
    seal_fixture(&server);
    drop(server);
    let report = Server::migrate_unified_copy(directory.path(), Some(&linux_evidence()), None).unwrap();
    let name = report["converted"][0].as_str().unwrap();
    let mapping: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
    let record = mapping["packages"][0]["functions"][0].clone();
    assert_eq!(record["old_impl_hash"], old_impl);

    // The unified build resolves the migrated declaration through the
    // production chain (plan item 053): the exact slot resolution, the
    // artifact discovery, eligibility exclusion, linkage selection and the
    // deterministic artifact choice, then the Function ABI Contract admission
    // of the emitted call.
    let fixtures = tempfile::tempdir().unwrap();
    let archive = static_archive_fixture(
        fixtures.path(),
        "support",
        "llmlang_migrated_double",
        "return value * 2;",
    );
    install_staged_archive(directory.path(), "linux-x86_64", &archive);
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let built = server
        .call("build_package", json!({
            "package_name": name, "target": "linux-x86_64", "artifact_kind": "c_shared",
        }))
        .unwrap();
    let imports = built["native_imports"].as_object().unwrap();
    assert_eq!(imports.len(), 1, "{built}");
    let import = imports.values().next().unwrap();
    assert_eq!(import["library"], "support", "{built}");
    assert_eq!(import["symbol"], "llmlang_migrated_double", "{built}");
    assert_eq!(import["linkage"], "static_archive", "{built}");
    assert_eq!(import["abi"], "linux-x86_64-sysv", "{built}");
    let resolutions = built["native_resolutions"].as_array().unwrap();
    assert_eq!(resolutions.len(), 1, "{built}");
    let resolution = &resolutions[0];
    assert_eq!(resolution["library"], "support", "{built}");
    assert_eq!(resolution["type"], "static_library_only", "{built}");
    assert_eq!(resolution["symbol"], "llmlang_migrated_double", "{built}");
    assert_eq!(resolution["abi"], "linux-x86_64-sysv", "{built}");
    assert_eq!(resolution["linkage"], "static", "{built}");
    assert_eq!(resolution["provenance"], "staged", "{built}");
    assert_eq!(resolution["contract"]["calling_convention"], "C", "{built}");
    assert_eq!(resolution["contract"]["target_abi"], "linux-x86_64-sysv", "{built}");
    assert_eq!(
        resolution["contract"]["parameters"][0]["placement"]["registers"],
        json!(["rdi"]),
        "{built}",
    );
    assert_eq!(
        resolution["contract"]["result"]["placement"]["registers"],
        json!(["rax"]),
        "{built}",
    );
}

#[test]
fn an_inline_c_import_with_a_signature_refuses() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_c_sig", &[], &[
        json!({"op": "put_function", "id": "reader", "signature": "(a: I32) -> I32",
               "arch": "x86_64", "os": "linux",
               "c_import": {"abi": LINUX_ABI, "symbol": "read", "linkage": "static_archive",
                            "library": "support"},
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    let mut program = package;
    let provider = program.tables["imports"].values().next().unwrap().clone();
    program.tables.remove("imports");
    let row = program.tables.get_mut("functions").unwrap().get_mut(&old_impl).unwrap();
    let symbol = row["canonical_body"]["foreign"]["symbol"].as_str().unwrap().to_owned();
    let fields = row.as_object_mut().unwrap();
    fields.remove("canonical_body");
    fields.insert(
        "c_import".into(),
        json!({
            "abi": provider["provider"]["abi"],
            "symbol": symbol,
            "linkage": provider["provider"]["linkage"],
            "library": provider["provider"]["library"],
            // An inline signature has no unified projection (IM-6, RF-22).
            // The archive carries a well-formed declaration that matches the
            // function signature; the migration refuses the family, not the
            // shape.
            "signature": {"parameters": ["int"], "result": null},
        }),
    );
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        "legacy inline C import carries a signature or an effect",
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn an_ambiguous_foreign_and_inline_import_refuses() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_c_both", &[], &[
        json!({"op": "put_function", "id": "reader", "signature": "(a: I32) -> I32",
               "arch": "x86_64", "os": "linux",
               "c_import": {"abi": LINUX_ABI, "symbol": "read", "linkage": "static_archive",
                            "library": "support"},
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    // The archive shape a corruption would produce: the V17 foreign body and
    // the V15 inline declaration on one row. The historical save validation
    // rejects the shape (`imported function also declares an inline
    // import`), so the fixture reconstructs the corrupted archive directly:
    // the catalog snapshot carries the ambiguous row and the package
    // directory carries agreeing metadata, which is all the conversion reads
    // before the classification refuses.
    let mut program = package;
    let provider = program.tables["imports"].values().next().unwrap().clone();
    let row = program.tables.get_mut("functions").unwrap().get_mut(&old_impl).unwrap();
    let fields = row.as_object_mut().unwrap();
    fields.insert(
        "c_import".into(),
        json!({
            "abi": provider["provider"]["abi"],
            "symbol": "read",
            "linkage": provider["provider"]["linkage"],
            "library": provider["provider"]["library"],
        }),
    );
    let id = snapshot_id(&program).unwrap();
    let path = server.package_path(&program).unwrap();
    fs::create_dir_all(&path).unwrap();
    write_atomic(
        &path.join("package.json"),
        &PackageMetadata {
            name: program.name.clone(),
            selection: program.selection.clone(),
            snapshot_id: id.clone(),
        },
    )
    .unwrap();
    server.state.snapshots.insert(id, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // RF-26: one row may not be both a foreign body and an inline import.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        "ambiguous historical foreign declaration",
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn a_legacy_structure_family_refuses() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_struct", &[], &[
        // The callable-effects edition owns the legacy structure family: the
        // authored row is keyed by the declaration shape, not the exact
        // layout identity.
        json!({"op": "put_structure", "id": "s1", "name": "fixture_struct.Record",
               "parents": [], "copy_policy": "copyable",
               "fields": [{"name": "amount", "type": "I64"}]}),
    ]);
    publish_fixture(&mut server, package);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // RF-24 (D-3): the legacy structure family has no exact projection.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        "legacy structure family has no exact projection for structures"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn an_entry_point_without_a_conversion_mapping_refuses() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let mut package = author_fixture(&mut server, "fixture_entry", &[], &[]);
    package.selection.entry_point = Some("f".repeat(64));
    publish_fixture(&mut server, package);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // RF-39: the entry point is one implementation before and after the
    // mapping; the dependency-family increment maps none.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!("no migration mapping for identity {}", "f".repeat(64))
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn a_binding_without_a_conversion_mapping_refuses() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_binding", &[], &[
        json!({"op": "put_interface", "id": "api", "name": "fixture_binding.api",
               "public_contract": {"local": "plain"}}),
        json!({"op": "put_function", "id": "work", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a; }",
               "provided_contract": {"local": "plain"}}),
        json!({"op": "bind", "interface": {"local": "api"}, "implementation": {"local": "work"},
               "expected_implementation": null, "arch": "", "os": ""}),
    ]);
    // The archive shape a corrupted catalog carries: the binding row names an
    // implementation identity outside the historical functions table, so no
    // conversion can map it.
    let bogus = "a".repeat(64);
    let mut program = package;
    let bindings = program.tables.get_mut("bindings").unwrap();
    let (_, row) = bindings.iter_mut().next().unwrap();
    row["impl_hash"] = json!(bogus.clone());
    publish_crafted_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // RF-39 (ID-3): the binding implementation is one implementation before
    // and after the mapping; an identity outside the mapping refuses the
    // package with the same diagnostic as the entry-point reference.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, format!("no migration mapping for identity {bogus}"), "{error}");
    assert_nothing_written(directory.path(), &state);
}

/// The unified publication projection of a migrated package (plan item 114):
/// the unified-side selection over the migrated rows — the mapped BINDINGS
/// row, the kept EXPORTS row and the mapped entry point as the explicit
/// roots (MS-1) and the closure over the package's own publication view
/// (MS-2) — reproduces the stamped SelectedManifest exactly, which is the
/// MS-4 comparison on the unified projection machinery. The stamped BINDINGS
/// row retains its target and rewrites its interface and carries the recomputed
/// VersionHash beside the mapped implementation (SB-1), and the
/// STATIC_VARIABLES table stays empty (SB-4): no historical profile carries
/// the table, the migration invents no static variable and no member carries
/// a lifecycle role.
#[test]
fn migrated_publication_projection_matches_the_stamped_manifest() {
    let directory = private_state_directory();
    let (old_id, old_impls, scoped_old) = bodies_fixture(directory.path());
    let double_old = old_impls["double"].clone();

    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let new_id = unified_key(report["converted"][0].as_str().unwrap());
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let historical = &reopened.state.snapshots[&old_id];
    let program = &reopened.state.snapshots[&new_id];
    let version_hash = Server::unified_version_hash(program).unwrap().to_owned();
    let manifest: llmlang_spg::selected_manifest::SelectedManifest =
        serde_json::from_value(
            program.tables["versions"][&version_hash]["selected_manifest"].clone(),
        )
        .unwrap();

    // The target stays fixed while both interface and implementation map.
    let old_interface = historical.tables["bindings"]
        .values()
        .next()
        .unwrap()["interface_hash"]
        .as_str()
        .unwrap()
        .to_owned();
    let signature = &historical.tables["functions"][&double_old]["function_signature_hash"];
    let old_row = &historical.tables["interfaces"][&old_interface];
    let interface = llmlang_spg::semantic_identity::interface_hash(
        old_row["name"].as_str().unwrap(), old_row["public_contract_hash"].as_str().unwrap(),
        signature.as_str().unwrap(),
    ).unwrap();
    assert_ne!(interface, old_interface);
    assert!(!program.tables["interfaces"].contains_key(&old_interface));
    assert_eq!(program.tables["interfaces"][&interface]["function_signature_hash"], *signature);
    let mapping: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
    let record = &mapping["packages"][0];
    assert_eq!(record["interfaces"], json!([{
        "old_interface_hash": old_interface, "new_interface_hash": interface,
        "function_signature_hash": signature,
    }]));
    assert_eq!(record["bindings"][0]["old_interface_hash"], old_interface);
    assert_eq!(program.tables["bindings"].len(), 1);
    let binding = program.tables["bindings"].values().next().unwrap();
    assert_eq!(binding["version_hash"], json!(version_hash), "{binding}");
    assert_eq!(binding["interface_hash"], json!(interface));
    assert_eq!(
        binding["impl_hash"],
        json!(mapping_impl(directory.path(), &double_old))
    );
    assert!(program
        .tables["bindings"]
        .contains_key(&format!("{version_hash}:{interface}::")));

    // SB-4: the static-variables table is empty and no member carries the
    // lifecycle role.
    assert!(program.tables["static_variables"].is_empty());
    assert!(manifest.static_variables.is_empty(), "{manifest:?}");

    // MS-1: the entry point is the one persisted semantic root; the binding
    // and export tuples are carried by their own keyed collections.
    assert_eq!(
        manifest.roots,
        vec![llmlang_spg::selected_manifest::SemanticRoot::EntryPoint {
            impl_hash: mapping_impl(directory.path(), &scoped_old),
        }],
        "{manifest:?}",
    );

    // MS-4 modulo the mapping: the keyed manifest collections equal the
    // historical publication selection — the binding tuple with its mapped
    // interface, the kept export declaration, the mapped entry-point and
    // bound implementations, and no structure, import or constant member.
    assert_eq!(manifest.bindings.len(), 1, "{manifest:?}");
    assert_eq!(manifest.bindings[0].interface_hash, interface);
    assert_eq!(manifest.bindings[0].arch, "");
    assert_eq!(manifest.bindings[0].os, "");
    assert_eq!(
        manifest.bindings[0].impl_hash,
        mapping_impl(directory.path(), &double_old)
    );
    assert_eq!(manifest.interfaces, vec![interface.clone()]);
    let mut implementations: Vec<String> = [&double_old, &scoped_old]
        .iter()
        .map(|old| mapping_impl(directory.path(), old))
        .collect();
    implementations.sort();
    assert_eq!(manifest.implementations, implementations, "{manifest:?}");
    let historical_export = historical.tables["exports"].values().next().unwrap();
    assert_eq!(manifest.exports.len(), 1, "{manifest:?}");
    assert_eq!(manifest.exports[0].interface_hash, interface);
    assert_eq!(
        serde_json::to_value(&manifest.exports[0].declaration).unwrap(),
        historical_export["declaration"],
    );
    assert!(manifest.structures.is_empty());
    assert!(manifest.structure_bindings.is_empty());
    assert!(manifest.constants.is_empty());
    assert!(manifest.imports.is_empty());

    // The unified publication projection — the verify diagnostic machinery —
    // recomputes the closure over the migrated rows and reproduces the
    // stamped manifest bytes for byte (the MS-4 comparison).
    let projection = publication::diagnostic(&reopened, program);
    assert_eq!(projection["available"], json!(true), "{projection}");
    assert_eq!(projection["version_hash"], json!(version_hash));
    assert_eq!(
        projection["projection"],
        program.tables["versions"][&version_hash]["selected_manifest"],
        "{projection}",
    );
}

/// The constants-only chain closes on its own membership (plan item 114): a
/// package without functions selects its whole constant set (MS-1) with the
/// constant identity kept (ID-6) and the explicit selection persisted as the
/// root role, and no provider row becomes a member (MS-2) — each migrated
/// package's manifest carries exactly its own members, and the unified
/// publication projection reproduces every stamped manifest.
#[test]
fn migrated_constants_only_chain_selects_its_own_membership() {
    let directory = private_state_directory();
    let (builtin_id, provider_id, consumer_id, _import_hash, _state) =
        chain_fixture(directory.path());
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    for (old_id, name) in [
        (&builtin_id, "fixture_builtin"),
        (&provider_id, "fixture_provider"),
        (&consumer_id, "fixture_consumer"),
    ] {
        let new_id = mapped_key(&report, old_id);
        let historical = &reopened.state.snapshots[old_id];
        let program = &reopened.state.snapshots[&new_id];
        let version_hash = Server::unified_version_hash(program).unwrap().to_owned();
        let manifest: llmlang_spg::selected_manifest::SelectedManifest =
            serde_json::from_value(
                program.tables["versions"][&version_hash]["selected_manifest"].clone(),
            )
            .unwrap();
        // MS-1: the constants-only publication selects the whole kept
        // constant set, and the explicit selection is the root role.
        let constants: Vec<String> =
            historical.tables["constants"].keys().cloned().collect();
        assert_eq!(manifest.constants, constants, "{name}");
        assert_eq!(
            manifest.roots,
            constants
                .iter()
                .map(|constant_hash| llmlang_spg::selected_manifest::SemanticRoot::Constant {
                    constant_hash: constant_hash.clone(),
                })
                .collect::<Vec<_>>(),
            "{name}: {manifest:?}",
        );
        // MS-2: the own publication view reaches no provider row — no
        // implementation, interface, structure or static-variable member.
        assert!(manifest.implementations.is_empty(), "{name}: {manifest:?}");
        assert!(manifest.interfaces.is_empty(), "{name}: {manifest:?}");
        assert!(manifest.structures.is_empty(), "{name}: {manifest:?}");
        assert!(manifest.structure_bindings.is_empty(), "{name}: {manifest:?}");
        assert!(manifest.static_variables.is_empty(), "{name}: {manifest:?}");
        // The unified publication projection reproduces the stamped manifest.
        let projection = publication::diagnostic(&reopened, program);
        assert_eq!(projection["available"], json!(true), "{name}: {projection}");
        assert_eq!(projection["version_hash"], json!(version_hash), "{name}");
        assert_eq!(
            projection["projection"],
            program.tables["versions"][&version_hash]["selected_manifest"],
            "{name}: {projection}",
        );
    }
    // The consumer's own manifest carries its declared import slots beside
    // its own constant: the slots are selection inputs, not provider members.
    let consumer_new = mapped_key(&report, &consumer_id);
    let consumer = &reopened.state.snapshots[&consumer_new];
    let version_hash = Server::unified_version_hash(consumer).unwrap();
    let manifest: llmlang_spg::selected_manifest::SelectedManifest =
        serde_json::from_value(
            consumer.tables["versions"][version_hash]["selected_manifest"].clone(),
        )
        .unwrap();
    assert_eq!(manifest.imports.len(), 2, "{manifest:?}");
    assert!(manifest
        .imports
        .iter()
        .all(|row| row.kind == llmlang_spg::unified_imports::ImportType::NativePackage));
}

/// The exact-layouts edition is the only historical storage that carries
/// exact STRUCTURE_BINDINGS rows, and it is outside the D-1 enabled set: the
/// preflight refuses the package before any structure row is examined
/// (RF-13), so the exact-family carry stays with the owner decision that
/// enables editions (plan item 122) and no migratable historical input
/// carries an exact structure row at this baseline — the callable-effects
/// storage format cannot represent one. The fixture is the exact-family
/// archive shape the exact-layout authoring path writes, published through
/// the production save path. Nothing is written.
#[test]
fn an_exact_layouts_structure_package_refuses_at_the_preflight() {
    use llmlang_spg::structure::Declaration;
    use llmlang_spg::structure_layout::{exact_declaration_row, ExactLayout, TargetAbiProfile};

    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let declaration: Declaration = serde_json::from_value(json!({
        "name": "fixture_exact.Socket", "parents": [], "copy_policy": "copyable",
        "fields": [{"name": "port", "type": "U16"}],
    }))
    .unwrap();
    let row = exact_declaration_row(&declaration, |_| unreachable!("scalar record")).unwrap();
    let structure = row["struct_impl_hash"].as_str().unwrap().to_owned();
    let target = TargetAbiProfile { abi: llmlang_spg::LINUX_X86_64_C_ABI.into(), version: 1 };
    let layout = ExactLayout::derive_record(
        &structure,
        &declaration,
        target.clone(),
        serde_json::from_value(json!({"port": {"byte_order": "net"}})).unwrap(),
        |_| None,
    )
    .unwrap();
    let layout_hash = layout.layout_hash().to_owned();
    let type_hash = layout.type_hash().unwrap().to_owned();
    let version_hash = changes::version_identity("1").unwrap();
    let binding_key = format!(
        "{version_hash}:{}:{}:{}",
        declaration.name, target.abi, target.version
    );
    let mut package = Package::empty(Manifest {
        language_version: llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION.into(),
        language_component_registry_digest: llmlang_spg::language_component_registry_digest(),
        dependencies: BTreeMap::new(),
    });
    for (table, key, value) in [
        ("structures", structure.clone(), row),
        ("structure_layouts", layout_hash.clone(), json!(layout)),
        ("structure_types", type_hash.clone(),
            json!({"type_hash": type_hash, "layout_hash": layout_hash})),
        ("structure_bindings", binding_key, json!({
            "version_hash": version_hash, "structure_name": declaration.name,
            "target_abi_profile": target, "type_hash": type_hash,
        })),
    ] {
        package.tables.get_mut(table).unwrap().insert(key, value);
    }
    let binding_hash = changes::binding_identity(&package, &version_hash).unwrap();
    package
        .tables
        .get_mut("versions")
        .unwrap()
        .insert(version_hash.clone(), json!({
            "version_hash": version_hash, "version": "1", "binding_hash": binding_hash,
        }));
    let program = Program {
        name: "fixture_exact".into(),
        selection: Selection {
            binding_version: Some("1".into()),
            entry_point: None,
            publication_projection: false,
        },
        manifest: package.manifest,
        tables: package.tables,
        unified: false,
    };
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);

    // D-1 (RF-13): the exact-layouts edition is not enabled for the unified
    // profile; the structure rows are never examined, and no destination is
    // created for the exact-family carry.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!(
            "language version {} is not enabled for the unified profile",
            llmlang_spg::EXACT_LAYOUTS_LANGUAGE_VERSION
        )
    );
    assert_nothing_written(directory.path(), &state);
}

/// Rehearse the four registered primitive wrappers on the archived fixture.
/// Each assumption must be attached to a newly derived body obligation.
#[test]
fn the_shipped_builtin_records_exact_primitive_assumptions() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let imported = server.import(&draft.join("packages/builtin")).unwrap();
    let old_id = imported["snapshot_id"].as_str().unwrap().to_owned();
    let old_program = server.state.snapshots[&old_id].clone();
    let syscall_old = old_program.tables["functions"]
        .iter()
        .find(|(_, row)| {
            row["canonical_body"]
                .as_str()
                .is_some_and(|body| body.contains("builtin__syscall"))
        })
        .map(|(key, _)| key.clone())
        .unwrap();
    // PF-2: the offline copy holds the saved package beside the sealed state.
    let label = old_program.selection.binding_version.as_deref().unwrap();
    let destination = server
        .root
        .join("packages")
        .join(&old_program.name)
        .join(label);
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    upgrade::copy_package_entry(&draft.join("packages/builtin"), &destination).unwrap();
    seal_fixture(&server);
    drop(server);
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let new_id = mapped_key(&report, &old_id);
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    assert!(reopened.state.snapshots.contains_key(&old_id));
    let converted = &reopened.state.snapshots[&new_id];
    let functions = &converted.tables["functions"];
    assert_eq!(functions.len(), 4);
    let restored = llmlang_spg::load(
        &reopened.package_path(converted).unwrap(),
        &llmlang_spg::SUPPORTED_LANGUAGE_VERSIONS,
        llmlang_spg::LoadOptions::default(),
    ).unwrap();
    for (key, row) in functions {
        let primitive = unified_source::primitive_name(row).unwrap().unwrap();
        let name = row["named_text"]["text"].as_str().unwrap();
        assert!(name.starts_with(&format!("{{ {primitive}(")), "{name}");
        assert_eq!(&restored.tables["functions"][key], row);
    }
    let syscall = mapping_impl(directory.path(), &syscall_old);
    let row = &functions[&syscall];
    assert_eq!(unified_source::primitive_name(row).unwrap(), Some("builtin__syscall"));
    let old_signature = old_program.tables["functions"][&syscall_old]["function_signature_hash"]
        .as_str().unwrap();
    let signature = row["function_signature_hash"].as_str().unwrap();
    assert_eq!(signature, "5b53e40873ea7f6caa58df1c20539be37d31eae4bd0f3a318416c5ede81de014");
    assert_ne!(syscall_old, syscall);
    assert_eq!(reopened.state.snapshots[&old_id].tables["function_signatures"][old_signature],
        old_program.tables["function_signatures"][old_signature]);
    assert!(!converted.tables["function_signatures"].contains_key(old_signature));
    assert_eq!(converted.package().function_signature(row).unwrap().typed["result"], "I64");
    let obligations = &converted.tables["verification_obligations"];
    let runs = &converted.tables["verification_runs"];
    assert_eq!(runs.len(), 4);
    assert_eq!(obligations.len(), 4);
    let mut verified = BTreeSet::new();
    for run in runs.values() {
        assert_eq!(run["status"], "ASSUMED");
        let obligation = &obligations[run["obligation_hash"].as_str().unwrap()];
        assert_eq!(obligation["kind"], "body_conformance");
        verified.insert(obligation["caller_impl_hash"].as_str().unwrap());
    }
    assert_eq!(verified, functions.keys().map(String::as_str).collect());
    // An assumed status without the verifier's exact registration cannot pass.
    assert!(check_migration_runs(converted, &BTreeSet::new()).is_err());
    drop(reopened);
    let repeated = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    assert_eq!(repeated["reused"], json!([BUILTIN]));
    assert_eq!(repeated["publications"], report["publications"]);
}

// Independent LLMLang prototypes and Apple arm64 LP64 placements for the
// shipped System declarations. A placement of [] denotes an anonymous
// variadic argument on the stack. Slice pairs occupy two integer registers.
struct DarwinDeclaration {
    symbol: &'static str,
    signature: &'static str,
    arguments: &'static [(u64, &'static [&'static str])],
    result_bytes: u64,
    pointer_only: &'static [usize],
    variadic_after: Option<usize>,
    effect: Option<llmlang_spg::CImportEffect>,
}

fn darwin_declarations() -> [DarwinDeclaration; 10] {
    use llmlang_spg::CImportEffect::{AcquireDescriptor, CloseDescriptor, ReadPrefix};

    let declaration = |symbol, signature, arguments, result_bytes, pointer_only, variadic_after, effect| {
        DarwinDeclaration { symbol, signature, arguments, result_bytes, pointer_only, variadic_after, effect }
    };
    [
        declaration("__error", "unsafe () -> CMutPtr<I32>", &[], 8, &[], None, None),
        declaration("close", "unsafe (fd: I32) -> I32", &[(4, &["x0"])], 4, &[], None, Some(CloseDescriptor)),
        declaration("lseek", "unsafe (fd: I32, offset: I64, origin: I32) -> I64",
            &[(4, &["x0"]), (8, &["x1"]), (4, &["x2"])], 8, &[], None, None),
        declaration("read", r#"unsafe (fd: I32, dst: "&mut [U8]") -> I64"#,
            &[(4, &["x0"]), (16, &["x1", "x2"])], 8, &[], None, Some(ReadPrefix)),
        declaration("write", r#"unsafe (fd: I32, src: "&[U8]") -> I64"#,
            &[(4, &["x0"]), (16, &["x1", "x2"])], 8, &[], None, None),
        declaration("stat", "unsafe (path: ByteSlice, result: MutSequence<U64>) -> I32",
            &[(8, &["x0"]), (8, &["x1"])], 4, &[0, 1], None, None),
        declaration("fstat", "unsafe (fd: I32, result: MutSequence<U64>) -> I32",
            &[(4, &["x0"]), (8, &["x1"])], 4, &[1], None, None),
        declaration("fcntl", "unsafe (fd: I32, command: I32) -> I32",
            &[(4, &["x0"]), (4, &["x1"])], 4, &[], Some(2), None),
        declaration("fcntl", "unsafe (fd: I32, command: I32, minimum: I32) -> I32",
            &[(4, &["x0"]), (4, &["x1"]), (4, &[])], 4, &[], Some(2), Some(AcquireDescriptor)),
        declaration("open", "unsafe (path: ByteSlice, flags: I32, mode: I32) -> I32",
            &[(8, &["x0"]), (4, &["x1"]), (4, &[])], 4, &[0], Some(2), Some(AcquireDescriptor)),
    ]
}

fn darwin_integer(byte_size: u64, registers: &[&str]) -> llmlang_spg::abi_contract::AbiValue {
    use llmlang_spg::abi_contract::{AbiValue, Placement, ValueClass};
    AbiValue {
        byte_size,
        byte_alignment: byte_size.min(8),
        class: ValueClass::Integer,
        placement: if registers.is_empty() {
            Placement::StackSlot { byte_offset: 0, byte_size: 8 }
        } else {
            Placement::Registers(registers.iter().map(ToString::to_string).collect())
        },
        layout: None,
    }
}

fn check_darwin_declaration_abi(
    package: &Package,
    row: &Value,
    expected: &DarwinDeclaration,
) -> llmlang_spg::abi_contract::FunctionAbiContract {
    use llmlang_spg::abi_contract::FunctionAbiContract;
    let provided = row["provided_contract_hash"].as_str().unwrap();
    let (effect, attributes) = foreign_contract_rules(&package.tables["contract_rules"], provided).unwrap();
    assert_eq!(effect, expected.effect, "{}", expected.signature);
    let expected_attributes = llmlang_spg::CImportCallAbi {
        pointer_only: expected.pointer_only.to_vec(), variadic_after: expected.variadic_after,
    };
    let recorded = (expected_attributes != Default::default()).then_some(&expected_attributes);
    assert_eq!(attributes.as_ref(), recorded, "{}", expected.signature);

    let signature_hash = row["function_signature_hash"].as_str().unwrap();
    let text = &package.tables["function_signatures"][signature_hash]["function_signature_content"];
    assert_eq!(text, expected.signature);
    let signature = package.function_signature(row).unwrap();
    let parameters: Vec<Value> = signature.typed["parameters"].as_array().unwrap()
        .iter().map(|parameter| parameter["type"].clone()).collect();
    let target = llmlang_spg::target_scope(row).unwrap();
    let result = &signature.typed["result"];
    let prove = |abi, target, parameters: &[Value], attributes| {
        llmlang_spg::unified_imports::prove_foreign_abi_compatibility(
            abi, target, &package.manifest.language_version, parameters, result, attributes,
        )
    };
    let actual = prove(MACOS_ABI, target, &parameters, attributes.as_ref()).unwrap();
    let reference = FunctionAbiContract {
        callbacks: Vec::new(),
        target_abi: "macos-aarch64-c",
        arch: "aarch64",
        os: "macos",
        calling_convention: "C",
        formula_version: 2,
        data_model: "LP64",
        attributes: expected_attributes,
        parameters: expected.arguments.iter().map(|(width, slots)| darwin_integer(*width, slots)).collect(),
        result: Some(darwin_integer(expected.result_bytes, &["x0"])),
    };
    let fixed = expected.variadic_after.unwrap_or(parameters.len());
    assert_eq!(actual, reference, "{}", expected.signature);

    let error = prove(MACOS_ABI, ("x86_64", "linux"), &parameters, attributes.as_ref()).unwrap_err();
    assert!(error.to_string().contains("does not match the exact target binding"), "{error}");
    if fixed < parameters.len() {
        let mut unpromoted = parameters.clone();
        unpromoted[fixed] = json!("U16");
        let error = prove(MACOS_ABI, target, &unpromoted, attributes.as_ref()).unwrap_err();
        assert!(error.to_string().contains("explicitly promoted"), "{error}");
    }
    if expected.symbol == "close" {
        let other = prove(MACOS_ABI, target, &[json!("I64")], attributes.as_ref()).unwrap();
        assert_ne!(other, actual, "widening fd must change the ABI contract");
    }
    if !parameters.is_empty() {
        let mut unsupported = parameters;
        unsupported[0] = json!("F80");
        assert!(prove(MACOS_ABI, target, &unsupported, attributes.as_ref()).is_err());
    }
    let wrong_convention = llmlang_spg::abi_contract::function_abi_contract(
        MACOS_ABI, "Rust", &package.manifest.language_version, &[], result,
        &BTreeMap::new(), &Default::default(),
    ).unwrap_err();
    assert!(wrong_convention.to_string().contains("unsupported foreign calling convention"));
    actual
}

/// Exercise the shipped declaration set through offline migration. This
/// checks the declared surfaces before artifact resolution. The owner
/// decision supplies the shared-library mapping for the exact System slot.
#[test]
fn the_shipped_darwin_io_converts_with_its_foreign_contract_rules() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let draft = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let imported = server.import(&draft.join("packages/darwin_io")).unwrap();
    let old_id = imported["snapshot_id"].as_str().unwrap().to_owned();
    let old_program = server.state.snapshots[&old_id].clone();
    // The only historical `imports` row, exactly as the inventory records it.
    let import_hash = old_program.tables["imports"].keys().next().unwrap().clone();
    assert_eq!(
        import_hash,
        "4871ea7f8c1947fcce8a5c9845f3cbaf84aeb7a9dbab0d2ce74eff310201f5ad"
    );
    // PF-2: the offline copy holds the saved package beside the sealed state.
    let label = old_program.selection.binding_version.as_deref().unwrap();
    let destination = server
        .root
        .join("packages")
        .join(&old_program.name)
        .join(label);
    fs::create_dir_all(destination.parent().unwrap()).unwrap();
    upgrade::copy_package_entry(&draft.join("packages/darwin_io"), &destination).unwrap();
    seal_fixture(&server);
    drop(server);

    // The owner decision (2026-12-15): the historical System import of
    // darwin_io is a shared library. The witness cites the migration
    // inventory that records the import row; its digest is the recorded
    // provenance source (EV-4).
    let witness = json!({
        "import_hash": import_hash,
        "linkage": "shared",
        "source_digest": file_digest(
            &draft.join("adr/implementation-073-075-migration-inventory.md"),
        ),
        "witness": "owner decision 2026-12-15: the darwin_io System import is a shared library",
    });
    let evidence = json!({
        "kind": EVIDENCE_KIND,
        "system_linkages": [witness],
        "abi_proofs": [abi_proof(MACOS_ABI)],
    });

    let references = darwin_declarations();
    let old_package = old_program.package();
    assert_eq!(old_package.tables["functions"].len(), references.len());
    let by_signature = |program: &Program| -> BTreeMap<String, Value> {
        let mut rows = BTreeMap::new();
        for row in program.tables["functions"].values() {
            let hash = row["function_signature_hash"].as_str().unwrap();
            let text = program.tables["function_signatures"][hash]["function_signature_content"].as_str().unwrap();
            assert!(rows.insert(text.into(), row.clone()).is_none(), "{text}");
        }
        rows
    };
    let historical = by_signature(&old_program);

    // The S5 linkage gate passes with the owner-decision witness, all ten
    // declarations convert, and the converted package publishes.
    let migrated =
        Server::migrate_unified_copy(directory.path(), Some(&evidence), None).unwrap();
    let new_id = mapped_key(&migrated, &old_id);
    assert_eq!(
        migrated["converted"].as_array().unwrap(),
        json!([old_program.name]).as_array().unwrap(),
        "{migrated}"
    );

    // INV-1: the historical snapshot is carried unchanged beside the state.
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    assert!(reopened.state.snapshots.contains_key(&old_id));
    let unified_program = &reopened.state.snapshots[&new_id];
    assert!(unified_program.unified);
    // ID-4: no old ImplHash survives; every declaration is the unified
    // canonical foreign envelope beside its kept signature and contract.
    let old_impls: Vec<&String> = old_program.tables["functions"].keys().collect();
    assert_eq!(unified_program.tables["functions"].len(), 10);
    for old in &old_impls {
        assert!(
            !unified_program.tables["functions"].contains_key(*old),
            "old identity {old} is retained",
        );
    }
    // ID-6: the CONTRACT_RULES table is carried unchanged, so every
    // declaration's recorded effect and call ABI read identically from the
    // converted package.
    assert_eq!(
        unified_program.tables["contract_rules"],
        old_program.tables["contract_rules"],
    );
    use llmlang_spg::unified_imports::{ForeignDeclaration, Import, ImportType};
    let package = unified_program.package();
    let converted = by_signature(unified_program);
    let imports = llmlang_spg::unified_imports::from_rows(&package.tables["imports"], true).unwrap();
    let system = Import { library: "System".into(), kind: ImportType::SharedLibraryOnly, version: None };
    assert_eq!(imports, [system.clone()]);
    let mut declaration_hashes = std::collections::BTreeSet::new();
    let mut prototype_hashes = std::collections::BTreeSet::new();
    for expected in &references {
        let old = &historical[expected.signature];
        let new = &converted[expected.signature];
        assert_eq!(old["canonical_body"], json!({"foreign": {"import_hash": import_hash, "symbol": expected.symbol}}));
        assert_eq!(old["function_signature_hash"], new["function_signature_hash"]);
        assert_eq!(old["provided_contract_hash"], new["provided_contract_hash"]);
        let declaration = ForeignDeclaration::from_body(&new["canonical_body"]).unwrap();
        assert_eq!(new["canonical_body"], json!({
            "encoding_version": 1,
            "foreign": {"library": "System", "type": "shared_library_only",
                        "symbol": expected.symbol, "callingConvention": "C"},
        }));
        assert_eq!(declaration.resolve(&imports).unwrap(), &system);
        let wrong_policy = Import { kind: ImportType::SharedLibraryFirst, ..system.clone() };
        let wrong_library = Import { library: "SystemAlias".into(), ..system.clone() };
        for wrong in [wrong_policy, wrong_library] {
            let error = declaration.resolve(&[wrong]).unwrap_err();
            assert!(error.to_string().contains("missing reachable import"), "{error}");
        }
        // The actual migrated FUNCTIONS record must be named, reversible,
        // and canonically re-encodable. The two fcntl declarations share a
        // symbol and declaration body, but have different prototypes.
        let key = new["impl_hash"].as_str().unwrap();
        let inspected = llmlang_spg::unified_record_proto_json(
            &package.manifest, "functions", key, new,
        ).unwrap();
        let mut function = llmlang_spg::semantic_identity::SemanticFunction::from_row(key, new).unwrap();
        assert_eq!(function.to_row().unwrap(), *new);
        assert_eq!(inspected["semanticBody"], new["canonical_body"]);
        assert_eq!(inspected["bodyHash"], function.body_hash);
        assert_eq!(inspected["implHash"], key);
        let text = llmlang_spg::named_function_text::NamedFunctionText::from_foreign(&declaration).unwrap();
        assert_eq!(function.named_text.as_ref(), Some(&text));
        assert_eq!(inspected["canonicalBody"], text.text);
        assert_eq!(text.text, format!(r#"extern "C" from "System" using shared_library_only symbol "{}";"#, expected.symbol));
        declaration_hashes.insert(function.body_hash.clone());
        assert!(prototype_hashes.insert(function.function_signature_hash.clone()));
        function.named_text.as_mut().unwrap().text = text.text.replace("System", "OtherSystem");
        assert!(function.validate().is_err());
        let old_abi = check_darwin_declaration_abi(&old_package, old, expected);
        let new_abi = check_darwin_declaration_abi(&package, new, expected);
        assert_eq!(old_abi, new_abi, "{}", expected.signature);
    }
    assert_eq!(declaration_hashes.len(), 9);
    assert_eq!(prototype_hashes.len(), 10);
    // The mapping record marks every transferred surface.
    let mapping: Value = read_object(&reopened.root.join(MAPPING_FILE)).unwrap();
    let records = mapping["packages"][0]["functions"].as_array().unwrap();
    assert_eq!(records.len(), 10, "{mapping}");
    let transferred: Vec<&str> = records
        .iter()
        .filter(|record| record["foreign_effect"].is_null() && record["foreign_abi"].is_null())
        .map(|record| record["symbol"].as_str().unwrap())
        .collect();
    assert_eq!(transferred.len(), 3, "the unruled declarations record no surface");
}

#[test]
fn historical_interfaces_require_one_prototype_across_targets() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let mut package = author_fixture(&mut server, "fixture_prototype", &[], &[
        json!({"op":"put_interface","id":"api","name":"fixture_prototype.api",
            "public_contract":{"local":"plain"}}),
        json!({"op":"put_function","id":"narrow","signature":"(a: I32) -> I32",
            "canonical_body":"{ return a; }","provided_contract":{"local":"plain"}}),
        json!({"op":"put_function","id":"wide","signature":"(a: I64) -> I64",
            "canonical_body":"{ return a; }","provided_contract":{"local":"plain"}}),
    ]);
    let old = package.tables["interfaces"].keys().next().unwrap().clone();
    let mut converted = package.tables.clone();
    let error = convert_interfaces(&package, &mut converted, &IdentityMap::new()).unwrap_err();
    assert!(error.message.contains(&old) && error.message.contains("found {}"));
    let targets = [("x86_64", "linux"), ("aarch64", "macos")];
    let version = package.tables["versions"].keys().next().unwrap().clone();
    let implementations: Vec<_> = package.tables["functions"].keys().cloned().collect();
    for ((arch, os), implementation) in targets.into_iter().zip(&implementations) {
        package.tables.get_mut("bindings").unwrap().insert(
            format!("{version}:{old}:{arch}:{os}"),
            json!({"version_hash":version, "interface_hash":old,
                "impl_hash":implementation, "arch":arch, "os":os}),
        );
    }
    publish_crafted_fixture(&mut server, package.clone());
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(error.message.contains(&old), "{error}");
    for row in package.tables["functions"].values() {
        assert!(error.message.contains(row["function_signature_hash"].as_str().unwrap()), "{error}");
    }
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn binding_merge_detects_conflicting_mapped_implementations() {
    let rows = BTreeMap::from([
        ("1".into(), json!({"interface_hash":"old","impl_hash":"a","arch":"","os":""})),
        ("2".into(), json!({"interface_hash":"old","impl_hash":"b","arch":"","os":""})),
    ]);
    let interfaces = BTreeMap::from([("old".into(), "new".into())]);
    let mut implementations = BTreeMap::from([
        ("a".into(), "first".into()), ("b".into(), "second".into()),
    ]);
    let error = convert_bindings(&rows, &interfaces, &implementations).unwrap_err();
    assert_eq!(error.message, "bindings new:: map to conflicting implementations");
    implementations.insert("b".into(), "first".into());
    let (bindings, records) = convert_bindings(&rows, &interfaces, &implementations).unwrap();
    assert_eq!(bindings.len(), 1);
    assert_eq!(records.len(), 2);
}

#[test]
fn a_migration_replaces_only_the_prior_live_publication() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let historical = author_fixture(&mut server, "fixture_live", &[], &[
        json!({"op":"put_constant","id":"answer","name":"fixture_live.answer",
            "type":"I64","value":"42"}),
    ]);
    let old = publish_fixture(&mut server, historical.clone());
    let prior = author_unified_fixture(&mut server, "fixture_live", EDITION, "candidate");
    let destination = server.package_path(&prior).unwrap();
    let prior_key = publish_fixture(&mut server, prior.clone());
    seal_fixture(&server);
    drop(server);
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let current = mapped_key(&report, &old);
    assert_eq!(prior_key, current);
    let server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let program = &server.state.snapshots[&current];
    assert_eq!(server.package_path(program).unwrap(), destination);
    assert!(!program.same_publication(&prior));
    assert!(server.state.snapshots.contains_key(&old));
    assert_eq!(fs::read_dir(destination.parent().unwrap()).unwrap().count(), 2);
    let (disk, key) = Server::load_snapshot(&destination).unwrap();
    assert_eq!(key, current);
    assert!(disk.same_publication(program));
    assert_eq!(disk.selection.binding_version, None);

    let graph = llmlang_spg::Graph::from_named_package(&program.package(), Some(&program.name)).unwrap();
    let mut claimed = program.tables["versions"].values().next().unwrap()["selected_manifest"].clone();
    claimed["constants"] = json!([]);
    let error = check_mapped_selection(&historical, &graph, &claimed, &IdentityMap::new(), &IdentityMap::new()).unwrap_err();
    assert_eq!(error.message, "selected manifest differs from the historical selection in constants");

    // A selected hash absent from the candidate fails closure independently
    // of the comparison against the historical roots.
    claimed["constants"] = json!(["f".repeat(64)]);
    let selection = serde_json::from_value(claimed.clone()).unwrap();
    assert!(llmlang_spg::graph_membership::validate_membership_closure(&graph, &selection).is_err());
    let mut conflicting = program.clone();
    conflicting.tables.get_mut("versions").unwrap().values_mut().next().unwrap()["selected_manifest"] = claimed;
    let error = server.check_version_hash_integrity(&conflicting).unwrap_err();
    assert!(error.message.starts_with("VersionHash integrity failure"), "{error}");
}

#[test]
fn abi_evidence_is_canonical_and_scoped() {
    let document = linux_evidence();
    let evidence = Evidence::validate(Some(&document)).unwrap();
    assert_eq!(evidence.digest, witness_digest(&document));
    assert_eq!(evidence.abi_proofs[LINUX_ABI], witness_digest(&abi_proof(LINUX_ABI)));
    assert!(evidence.check_scope(&BTreeMap::new()).unwrap_err().message.contains("absent from the scope"));
    for (field, invalid) in [
        ("abi", "unknown"), ("calling_convention", "Rust"), ("witness", ""), ("source_digest", "x"),
    ] {
        let mut malformed = document.clone();
        malformed["abi_proofs"][0][field] = json!(invalid);
        assert!(Evidence::validate(Some(&malformed)).is_err(), "{field}");
    }
    let mut duplicate = document;
    duplicate["abi_proofs"] = json!([abi_proof(LINUX_ABI), abi_proof(LINUX_ABI)]);
    assert!(Evidence::validate(Some(&duplicate)).is_err());
}

#[test]
fn unselected_rows_and_toolchain_literals_are_checked_before_conversion() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let mut program = author_fixture(&mut server, "fixture_literal", &[], &[
        json!({"op":"put_function","id":"unused","signature":"(a: I32) -> I32",
            "canonical_body":"{ return a; }","provided_contract":{"local":"plain"}}),
    ]);
    program.tables.get_mut("functions").unwrap().clear();
    let (id, signature) = program.tables.get_mut("function_signatures").unwrap().iter_mut().next().unwrap();
    let id = id.clone();
    signature["function_signature_content"] = json!("() -> I64");
    assert_eq!(check_carried_rows(&program).unwrap_err().message, format!("invalid function_signatures identity {id}"));
    for &(legacy, _) in upgrade::ARCHIVED_SYSCALL_COPIES {
        program.tables.get_mut("functions").unwrap().insert(legacy.into(), json!({}));
        let error = check_literal_registry(&program, "fixture").unwrap_err();
        assert!(error.message.ends_with(legacy), "{error}");
        program.tables.get_mut("functions").unwrap().clear();
    }
}

fn verification_fixture(directory: &Path, valid: bool) -> String {
    let mut server = Server::open_with_store(directory, StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_proof", &[], &[
        json!({"op":"put_contract","id":"difference","rules":[
            {"kind":"requires","predicate":"left == 10"},
            {"kind":"requires","predicate":"right == 3"},
            {"kind":"ensures","predicate":"result == 7"}
        ]}),
        json!({"op":"put_function","id":"callee","signature":"(left: I32, right: I32) -> I32",
            "canonical_body":"{ return left - right; }","provided_contract":{"local":"difference"}}),
        json!({"op":"put_contract","id":"seven","rules":[
            {"kind":"ensures","predicate":"result == 7"}
        ]}),
        json!({"op":"put_function","id":"caller","signature":"() -> I32",
            "canonical_body":"{ return 7i32; }","provided_contract":{"local":"seven"}}),
    ]);
    let (callee, row) = package.tables["functions"].iter()
        .find(|(_, row)| row["canonical_body"] == "{ return left - right; }").unwrap();
    let caller = package.tables["functions"].keys().find(|id| *id != callee).unwrap().clone();
    let contract = row["provided_contract_hash"].as_str().unwrap();
    let arguments = if valid { "10i32, 3i32" } else { "3i32, 10i32" };
    let body = format!(r#"{{ return call("{callee}", "{contract}", {arguments}); }}"#);
    let (mut program, caller) = rebody_fixture(package, &caller, body, ("", ""));
    program.selection.entry_point = Some(caller);
    let old = publish_fixture(&mut server, program);
    seal_fixture(&server);
    old
}

/// The scalar backend records a verified verdict without an inline certificate.
/// The historical stdlib iterator rule also produces a checked Boolean
/// certificate, so this one revision exercises both forms of evidence.
fn certified_historical_program(server: &mut Server) -> Program {
    let mut program = author_fixture(server, "stdlib", &[], &[
        json!({"op":"put_contract","id":"zero","rules":[
            {"kind":"ensures","predicate":"result == 0"}
        ]}),
        json!({"op":"put_function","id":"main","signature":"() -> I32",
            "canonical_body":"{ return 0i32; }","provided_contract":{"local":"zero"}}),
        json!({"op":"put_contract","id":"first","rules":[
            {"kind":"ensures","predicate":"first_iterator_event(value)"}
        ]}),
        json!({"op":"put_function","id":"event","signature":"<T>(value: MutIterator<T>) -> Option<T>",
            "canonical_body":"{ for item in value { return Some(item); } None }",
            "provided_contract":{"local":"first"}}),
    ]);
    let caller = program.tables["functions"].iter()
        .find(|(_, row)| row["canonical_body"] == "{ return 0i32; }").unwrap().0.clone();
    let event = program.tables["functions"].keys().find(|id| *id != &caller).unwrap().clone();
    program.selection.entry_point = Some(caller.clone());
    server.validate_edit(&mut program).unwrap();
    let package = server.validate(&program).unwrap();
    let reply = server.backend("verify", &program, &package, None).unwrap();
    assert_eq!(reply["report"]["status"], "VERIFIED", "{reply}");
    let mut verification = json!({"report":reply});
    verification_runs::record(server, &mut program, &mut verification).unwrap();
    let runs = &program.tables["verification_runs"];
    let owner = |run: &Value| {
        &program.tables["verification_obligations"][run["obligation_hash"].as_str().unwrap()]["caller_impl_hash"]
    };
    assert!(runs.values().any(|run| owner(run) == &caller && run["status"] == "VERIFIED"));
    assert!(runs.values().any(|run| owner(run) == &event && run["status"] == "VERIFIED"
        && run["certificate"]["format"] == boolean_certificates::FORMAT));

    // Retire the helper but retain both historical runs and their obligations
    // unchanged, just as a subsequent revision can retain an earlier history.
    program.tables.get_mut("functions").unwrap().remove(&event).unwrap();
    program
}

#[test]
#[ignore = "requires Boogie and Z3"]
fn migration_records_a_proved_call_and_refuses_a_counterexample() {
    let directory = private_state_directory();
    let old = verification_fixture(directory.path(), true);
    let original_path = directory.path().join("packages/fixture_proof/1");
    let original_files = digest_tree(&original_path);
    assert!(!original_files.is_empty());
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let id = mapped_key(&report, &old);
    let server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let program = &server.state.snapshots[&id];
    let obligations = &program.tables["verification_obligations"];
    assert!(obligations.values().any(|row| row["kind"] == "call_compatibility"));
    assert!(obligations.values().any(|row| row["kind"] == "body_conformance"));
    assert_eq!(program.tables["verification_runs"].len(), obligations.len());
    for run in program.tables["verification_runs"].values() {
        assert_eq!(run["status"], "VERIFIED");
        assert!(obligations.contains_key(run["obligation_hash"].as_str().unwrap()));
    }
    let mapping: Value = read_object(&server.root.join(MAPPING_FILE)).unwrap();
    let calls = mapping["packages"][0]["derived_calls"].as_array().unwrap();
    assert!(!calls.is_empty());
    for call in calls {
        assert_eq!(obligations[call.as_str().unwrap()]["kind"], "call_compatibility");
    }
    let historical = &server.state.snapshots[&old];
    let old_caller = historical.selection.entry_point.as_ref().unwrap();
    let old_callee = historical.tables["functions"].keys().find(|key| *key != old_caller).unwrap();
    let new_caller = mapping_impl(directory.path(), old_caller);
    let new_callee = mapping_impl(directory.path(), old_callee);
    assert_ne!(&new_callee, old_callee);
    let contract = &historical.tables["functions"][old_callee]["provided_contract_hash"];
    let (loaded, loaded_id) = Server::load_snapshot(&server.package_path(program).unwrap()).unwrap();
    assert_eq!(loaded_id, id);
    let caller = &loaded.tables["functions"][&new_caller];
    let expected = json!({"encoding_version": 1, "body": {
        "parameters": [], "result": "i32", "statements": [
            {"kind": "return", "value": {"kind": "direct_call",
                "reference": {"impl_hash": new_callee, "required_contract_hash": contract},
                "signature": {"parameters": ["i32", "i32"], "result": "i32"},
                "arguments": [
                    {"kind": "integer", "ty": "i32", "value": "10"},
                    {"kind": "integer", "ty": "i32", "value": "3"}
                ]}}
        ],
    }});
    assert_eq!(caller["canonical_body"], expected);
    assert_eq!(caller["named_text"]["version"], 1);
    assert_eq!(caller["named_text"]["text"], format!(
        r#"{{ return call("{new_callee}", "{}", 10i32, 3i32); }}"#,
        contract.as_str().unwrap(),
    ));
    let digest = |domain: &str, preimage: &Value| {
        let mut hash = Sha256::new();
        hash.update(domain.as_bytes());
        hash.update([0]);
        hash.update(serde_json::to_vec(preimage).unwrap());
        format!("{:x}", hash.finalize())
    };
    let expected_body = digest("llmlang-semantic-ast/v1", &expected);
    assert_eq!(caller["body_hash"], expected_body);
    assert_eq!(new_caller, digest("llmlang-implementation/v2", &json!({
        "function_signature_hash": caller["function_signature_hash"],
        "body_hash": expected_body,
        "provided_contract_hash": caller["provided_contract_hash"],
    })));
    assert_eq!(digest_tree(&original_path), original_files);
    drop(server);

    let directory = private_state_directory();
    verification_fixture(directory.path(), false);
    let original_path = directory.path().join("packages/fixture_proof/1");
    let original_files = digest_tree(&original_path);
    let state = file_digest(&directory.path().join("state.json"));
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(error.message.starts_with("mandatory obligation ") && error.message.ends_with(" is REJECTED"), "{error}");
    assert_nothing_written(directory.path(), &state);
    assert_eq!(digest_tree(&original_path), original_files);

    // U117. Convert a revision with actual historical evidence. Only fresh
    // runs may survive, and the retired iterator's certificate cannot migrate.
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let historical = certified_historical_program(&mut server);
    let old = publish_fixture(&mut server, historical.clone());
    seal_fixture(&server);
    drop(server);
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let id = mapped_key(&report, &old);
    let server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let converted = &server.state.snapshots[&id];
    let runs = &converted.tables["verification_runs"];
    assert!(!runs.is_empty());
    let mapping: Value = read_object(&server.root.join(MAPPING_FILE)).unwrap();
    for table in ["verification_obligations", "verification_runs"] {
        let historical_keys: Vec<_> = historical.tables[table].keys().collect();
        assert!(!historical_keys.is_empty());
        assert_eq!(mapping["packages"][0]["row_keys"]["discarded"][table], json!(historical_keys));
    }
    let old_certificate = historical.tables["verification_runs"].values()
        .find_map(|run| run.get("certificate")).unwrap();
    for (key, run) in runs {
        assert_eq!(run["status"], "VERIFIED");
        assert!(!historical.tables["verification_runs"].contains_key(key));
        assert_ne!(run.get("certificate"), Some(old_certificate));
        let obligation = run["obligation_hash"].as_str().unwrap();
        assert!(!historical.tables["verification_obligations"].contains_key(obligation));
        assert!(converted.tables["verification_obligations"].contains_key(obligation));
    }
    drop(server);

    // Keep that same proof history but violate the scalar postcondition.
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let caller = historical.selection.entry_point.clone().unwrap();
    let (mut changed, new_entry) = rebody_fixture(
        historical.clone(), &caller, "{ return 1i32; }".into(), ("", ""),
    );
    assert_ne!(new_entry, caller);
    for table in ["verification_obligations", "verification_runs"] {
        assert_eq!(changed.tables[table], historical.tables[table]);
    }
    changed.selection.entry_point = Some(new_entry);
    publish_fixture(&mut server, changed);
    seal_fixture(&server);
    drop(server);
    let state = file_digest(&directory.path().join("state.json"));
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(error.message.starts_with("mandatory obligation ") && error.message.ends_with(" is REJECTED"), "{error}");
    assert_nothing_written(directory.path(), &state);
}

#[test]
#[ignore = "requires Boogie and Z3"]
fn verified_migrations_in_separate_processes_preserve_deterministic_outputs() {
    const CHILD: &str = "LLMLANG_TEST_MIGRATION_DETERMINISM_STATE";
    if let Some(directory) = std::env::var_os(CHILD) {
        Server::migrate_unified_copy(Path::new(&directory), None, None).unwrap();
        return;
    }

    let left = private_state_directory();
    let right = private_state_directory();
    let old = verification_fixture(left.path(), true);
    assert_eq!(old, verification_fixture(right.path(), true));
    assert_eq!(digest_tree(left.path()), digest_tree(right.path()));

    // Independent process, working directory and tool caches per run, with
    // the same server binary and solver build (DT-1).
    let migrate = |directory: &Path| {
        let scratch = private_state_directory();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact",
                "migration::tests::verified_migrations_in_separate_processes_preserve_deterministic_outputs"])
            .current_dir(scratch.path()).env(CHILD, directory)
            .env("TMPDIR", scratch.path()).env("XDG_CACHE_HOME", scratch.path())
            .output().unwrap();
        assert!(result.status.success(), "{}\n{}", String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr));

        let mapping: Value = read_object(&directory.join(MAPPING_FILE)).unwrap();
        assert_eq!(mapping["packages"].as_array().unwrap().len(), 1);
        let record = &mapping["packages"][0];
        assert_eq!(record["old_snapshot_id"], old);
        let key = unified_key(record["package"].as_str().unwrap());
        let server = Server::open_with_store(directory, StateStore::Json).unwrap();
        let mut program = server.state.snapshots[&key].clone();
        assert_eq!(program.publication_inputs().unwrap()["imports"], record["import_pins"]);
        let version = Server::unified_version_hash(&program).unwrap();
        assert_eq!(record["new_version_hash"], version);
        assert!(program.tables["versions"][version]["selected_manifest"].is_object());
        let package = server.package_path(&program).unwrap();

        // DT-2..DT-5. Check every real run before comparing its evidence.
        let runs = std::mem::take(program.tables.get_mut("verification_runs").unwrap());
        let obligations = &program.tables["verification_obligations"];
        assert!(!runs.is_empty());
        assert_eq!(runs.len(), obligations.len());
        let mut evidence = Vec::new();
        for (key, row) in &runs {
            let obligation = row["obligation_hash"].as_str().unwrap();
            assert!(obligations.contains_key(obligation));
            assert_eq!(row["status"], "VERIFIED");
            let checked = row["checked_at"].as_str().unwrap();
            assert!(checked.parse::<u128>().unwrap() > 0);
            assert_eq!(row["run_id"], *key);
            assert_eq!(*key, hash(&("llmlang-verification-run/v2", obligation,
                "VERIFIED", row["toolchain_digest"].as_str().unwrap(), checked)).unwrap());
            evidence.push(json!([obligation, row["status"], row["certificate"]]).to_string());
        }
        evidence.sort();
        // The mapping includes the derived call obligations. The backend adds the
        // body obligations at verification, so rederive the former exactly
        // as in VF-2 and retain both kinds in the table comparison below.
        let mut before = program.clone();
        before.tables.get_mut("verification_obligations").unwrap().clear();
        server.validate_edit(&mut before).unwrap();
        assert!(before.tables["verification_obligations"].values()
            .any(|row| row["kind"] == "call_compatibility"));
        assert!(obligations.values().any(|row| row["kind"] == "body_conformance"));
        assert_eq!(json!(before.tables["verification_obligations"].keys().collect::<Vec<_>>()),
            record["derived_calls"]);
        assert_eq!(before.publication_inputs().unwrap(), program.publication_inputs().unwrap());
        (mapping, program, evidence, package)
    };

    let (mapping, program, evidence, package) = migrate(left.path());
    let (other_mapping, other, other_evidence, other_package) = migrate(right.path());
    assert_eq!(mapping, other_mapping);
    assert_eq!(json!(program), json!(other));
    assert_eq!(evidence, other_evidence);
    assert_eq!(program.tables.len(), 17);
    let compare = |file: &str| {
        assert!(fs::read(package.join(file)).unwrap() == fs::read(other_package.join(file)).unwrap(),
            "different canonical bytes for {file}");
    };
    compare("manifest.pb");
    compare("package.pb");
    for table in program.tables.keys().filter(|name| *name != "verification_runs") {
        compare(&format!("{table}.dump"));
        compare(&format!("{table}.index.pb"));
    }
}

#[test]
fn unavailable_verifier_aborts_the_whole_run() {
    // Configure the verifier in an isolated process so parallel tests keep
    // their own toolchain and environment.
    const CHILD: &str = "LLMLANG_MIGRATION_MISSING_VERIFIER_TEST";
    if std::env::var_os(CHILD).is_none() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "migration::tests::unavailable_verifier_aborts_the_whole_run"])
            .env(CHILD, "1").env("BOOGIE", "/nonexistent/boogie")
            .env("Z3", "/nonexistent/z3").env("PATH", "")
            .output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
        return;
    }
    let directory = private_state_directory();
    verification_fixture(directory.path(), true);
    let state = file_digest(&directory.path().join("state.json"));
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.code, "ToolError", "{error}");
    assert!(error.message.contains("Boogie"), "{error}");
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn mapping_traces_preserved_and_restamped_rows_by_their_storage_keys() {
    let directory = private_state_directory();
    let (old_id, _, _) = bodies_fixture(directory.path());
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let path = directory.path().join(MAPPING_FILE);
    let mut mapping: Value = read_object(&path).unwrap();
    let record = &mapping["packages"][0];
    let server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let source = &server.state.snapshots[&old_id];
    let target = &server.state.snapshots[&mapped_key(&report, &old_id)];
    let trace = &record["row_keys"];
    assert_eq!(record["old_snapshot_id"], old_id);
    for table in ["contracts", "function_signatures"] {
        let keys: Vec<_> = source.tables[table].keys().collect();
        assert!(!keys.is_empty());
        assert_eq!(trace["preserved"][table], json!(keys));
        assert_eq!(source.tables[table], target.tables[table]);
    }
    for table in ["bindings", "exports"] {
        let keys = trace["restamped"][table].as_object().unwrap();
        assert_eq!(keys.len(), source.tables[table].len());
        assert_eq!(keys.len(), 1);
        for (old, row) in &source.tables[table] {
            let new = keys[old].as_str().unwrap();
            assert_ne!(old, new);
            let mapped = &target.tables[table][new];
            assert_eq!(mapped["version_hash"], record["new_version_hash"]);
            assert_eq!(mapped["interface_hash"], record["interfaces"][0]["new_interface_hash"]);
            assert_eq!(row["interface_hash"], record["interfaces"][0]["old_interface_hash"]);
            if table == "bindings" {
                assert_eq!(mapped["impl_hash"], record["bindings"][0]["new_impl_hash"]);
            } else {
                assert_eq!(row["declaration"], mapped["declaration"]);
            }
        }
    }
    drop(server);
    // A complete trace is required for every output of this algorithm.
    let mut previous = mapping.clone();
    previous["packages"][0].as_object_mut().unwrap().remove("row_keys");
    write_object(&path, &previous).unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(error.message.contains("mapping differs"), "{error}");
    assert_eq!(read_object::<Value>(&path).unwrap(), previous);
    // Row provenance cannot be silently replaced even when version and pins agree.
    mapping["packages"][0]["row_keys"]["preserved"]["contracts"] = json!([]);
    write_object(&path, &mapping).unwrap();
    let before = digest_tree(directory.path());
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(error.message.contains("row keys"), "{error}");
    assert_eq!(before, digest_tree(directory.path()));
}

// Test the key transformation in isolation. This does not enable the
// exact-layout edition at the migration preflight.
#[test]
fn restamped_structure_key_requires_the_same_profile_and_type() {
    let stamps = |version: &str| {
        let binding = json!({
            "version_hash": version, "structure_name": "example.Socket",
            "target_abi_profile": {"abi": LINUX_ABI, "version": 1},
            "type_hash": "1".repeat(64),
        });
        let key = format!("{version}:example.Socket:{LINUX_ABI}:1");
        let tables = Tables::from([
            ("bindings".into(), Rows::new()),
            ("exports".into(), Rows::new()),
            ("structure_bindings".into(), Rows::from([(key.clone(), binding)])),
        ]);
        (key, tables)
    };
    let version = "b".repeat(64);
    let (old, source) = stamps(&"a".repeat(64));
    let (new, mut target) = stamps(&version);
    let trace = |target: &Tables| restamped_keys(
        &source, target, &version, &IdentityMap::new(), &IdentityMap::new(),
    );
    assert_eq!(trace(&target).unwrap()["structure_bindings"][&old], new);
    let mut extra = target.clone();
    extra.get_mut("structure_bindings").unwrap().insert("extra".into(), target["structure_bindings"][&new].clone());
    assert!(trace(&extra).unwrap_err().message.contains("untraced destination row"));
    target.get_mut("structure_bindings").unwrap().get_mut(&new).unwrap()["type_hash"] =
        json!("2".repeat(64));
    assert!(trace(&target).unwrap_err().message.contains("inconsistent mapped structure_bindings"));
    target.get_mut("structure_bindings").unwrap().clear();
    assert!(trace(&target).unwrap_err().message.contains("missing mapped structure_bindings"));
}

#[test]
fn empty_scope_preserves_the_historical_state_and_previous_mapping() {
    let directory = private_state_directory();
    let root = directory.path();
    let (_, _, _, _, state) = chain_fixture(root);
    let no_change = json!({"converted": [], "reused": [], "publications": {}});
    assert_eq!(Server::migrate_unified_copy(root, None, Some(&[])).unwrap(), no_change);
    assert_nothing_written(root, &state);
    Server::migrate_unified_copy(root, None, None).unwrap();
    let mapping = file_digest(&root.join(MAPPING_FILE));
    let state = file_digest(&root.join("state.pb"));
    assert_eq!(Server::migrate_unified_copy(root, None, Some(&[])).unwrap(), no_change);
    assert_eq!(file_digest(&root.join(MAPPING_FILE)), mapping);
    assert_eq!(file_digest(&root.join("state.pb")), state);
}

#[test]
fn failed_reproducibility_and_destination_checks_leave_the_catalog_intact() {
    let directory = private_state_directory();
    let (_, _, _, _, state) = chain_fixture(directory.path());
    let unexpected = directory.path().join("packages/fixture_provider/@unified");
    fs::create_dir(&unexpected).unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "package destination already exists");
    assert_nothing_written(directory.path(), &state);
    fs::remove_dir(unexpected).unwrap();
    Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let state = file_digest(&directory.path().join("state.pb"));
    let path = directory.path().join(MAPPING_FILE);
    let mapping: Value = read_object(&path).unwrap();
    for field in ["new_version_hash", "import_pins", "derived_calls"] {
        let mut tampered = mapping.clone();
        tampered["packages"][0][field] = json!("f".repeat(64));
        write_object(&path, &tampered).unwrap();
        let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
        assert!(error.message.starts_with("migration is not reproducible for snapshot "), "{error}");
        assert_eq!(file_digest(&directory.path().join("state.pb")), state);
        assert_eq!(read_object::<Value>(&path).unwrap(), tampered);
    }
    for id in [Value::Null, json!("f".repeat(64))] {
        let mut tampered = mapping.clone();
        tampered["packages"][0]["old_snapshot_id"] = id;
        write_object(&path, &tampered).unwrap();
        let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
        assert_eq!(error.message, "invalid historical input in migration mapping");
        assert_eq!(read_object::<Value>(&path).unwrap(), tampered);
    }
    write_object(&path, &mapping).unwrap();

    // The live directory must exist even when the conversion would
    // re-create exactly the catalogued version and pins.
    let live = directory.path().join("packages/fixture_provider/@unified");
    fs::rename(&live, directory.path().join("detached")).unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "the current publication is missing its live directory");
    assert!(!live.exists());
    assert_eq!(file_digest(&directory.path().join("state.pb")), state);
    assert_eq!(read_object::<Value>(&path).unwrap(), mapping);
}

#[test]
fn scoped_migration_refuses_a_misplaced_historical_package() {
    let directory = private_state_directory();
    let root = directory.path();
    let (_, _, _, _, state) = chain_fixture(root);
    let consumer = root.join("packages/fixture_consumer");
    fs::rename(consumer.join("1"), consumer.join("2")).unwrap();
    let before = digest_tree(&root.join("packages"));
    let scope = [("fixture_builtin".to_owned(), "1".to_owned())];
    let error = Server::migrate_unified_copy(root, None, Some(&scope)).unwrap_err();
    assert!(error.message.contains("fixture_consumer/2: package stored at the wrong path"), "{error}");
    assert_eq!(digest_tree(&root.join("packages")), before);
    assert_nothing_written(root, &state);
}

#[test]
fn migration_preserves_workspace_receipts_across_recovery_and_refuses_damage() {
    let directory = private_state_directory();
    let root = directory.path();
    chain_fixture(root);
    let mut server = Server::open_with_store(root, StateStore::File).unwrap();
    let workspace = server.call("create_package", json!({
        "name": "fixture_draft", "language_version": EDITION, "unified": true,
    })).unwrap();
    let id = workspace["workspace_id"].as_str().unwrap();
    let request = json!({
        "workspace_id": id, "expected_revision": 0, "idempotency_key": "edit",
        "operations": [{"op": "set_version", "version": "1", "expected_version": null}],
    });
    let result = server.call("apply_change_set", request.clone()).unwrap();
    drop(server);

    crate::transaction_tests::interrupt(root, "packages", Value::Null);
    Server::migrate_unified_copy(root, None, None).unwrap();
    let mut server = Server::open_with_store(root, StateStore::File).unwrap();
    assert_eq!(server.call("apply_change_set", request).unwrap(), result);
    server.state.workspaces.get_mut(id).unwrap().requests.get_mut("edit").unwrap().digest.clear();
    seal_fixture(&server);
    drop(server);

    let before = digest_tree(root);
    let error = Server::migrate_unified_copy(root, None, None).unwrap_err();
    assert!(error.message.contains("invalid workspace receipt"), "{error}");
    assert_eq!(digest_tree(root), before);
}

#[test]
fn scoped_migration_cannot_install_an_unreadable_historical_catalog() {
    let directory = private_state_directory();
    let root = directory.path();
    let (_, _, consumer, _, _) = chain_fixture(root);
    let mut state: State = read_json(&root.join("state.json")).unwrap();
    let misplaced = state.snapshots.remove(&consumer).unwrap();
    state.snapshots.insert("f".repeat(64), misplaced);
    write_atomic(&root.join("state.json"), &state).unwrap();
    let state = file_digest(&root.join("state.json"));
    let scope = [("fixture_builtin".to_owned(), "1".to_owned())];
    let error = Server::migrate_unified_copy(root, None, Some(&scope)).unwrap_err();
    assert!(error.message.contains("invalid key"), "{error}");
    assert_nothing_written(root, &state);
}

#[test]
fn staged_mismatch_and_interrupted_swap_preserve_recovery_inputs() {
    let directory = private_state_directory();
    let (_, _, _, _, state) = chain_fixture(directory.path());
    let root = directory.path();
    let server = Server::open_with_store(root, StateStore::Json).unwrap();
    let staging = root.join(STAGING_DIR);
    let evidence = Evidence::validate(None).unwrap();
    let stage = || build_staging(&server, &server.state.snapshots, &[], &evidence).unwrap();
    let check = || verify_staging(&server, &server.state.snapshots, &[], &evidence);
    stage();
    let file = staging.join("packages/fixture_provider/1/package.json");
    fs::write(&file, b"wrong bytes").unwrap();
    let error = check().unwrap_err();
    assert!(error.message.contains("staged file differs from its source"), "{error}");
    assert_eq!(file_digest(&root.join("state.json")), state);

    stage();
    let mut altered = mapping_document(&[], &evidence);
    altered["packages"] = json!([{}]);
    write_object(&staging.join(MAPPING_FILE), &altered).unwrap();
    assert!(check().unwrap_err().message.contains("migration mapping differs"));
    assert_eq!(file_digest(&root.join("state.json")), state);

    stage();
    check().unwrap();
    // Prevent only the final mapping rename, after the old generation has
    // moved. The journal and mapping must remain intact for roll-forward.
    fs::create_dir(root.join(MAPPING_FILE)).unwrap();
    assert_eq!(journal_and_swap(&server).unwrap_err().code, "IoError");
    assert!(root.join(JOURNAL_FILE).exists());
    assert!(staging.join(MAPPING_FILE).is_file());
    fs::remove_dir(root.join(MAPPING_FILE)).unwrap();
    replay_journal(root).unwrap();
    assert!(!root.join(JOURNAL_FILE).exists());
    assert!(root.join(MAPPING_FILE).is_file());
    let recovered: State = read_object(&root.join("state.pb")).unwrap();
    assert_eq!(json!(recovered), json!(server.state));
    assert!(!root.join("state.json").exists());
}

#[test]
fn damaged_preflight_inputs_never_publish() {
    for (case, expected) in [
        ("oversize", "record exceeds byte limit"),
        ("layout", "server state uses another package table layout"),
        ("missing", "server state has an unresolved binding version"),
        ("ambiguous", "ambiguous dependency duplicate@1"),
        ("identity", "failed its identity check"),
        ("metadata", "saved package metadata disagrees with its snapshot"),
        ("versions", "holds 0 publications"),
        ("unsafe_name", "package names and binding versions must be safe path components"),
        ("import", "legacy import row key mismatch"),
        ("body", "missing legacy function body"),
    ] {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
        let mut program = author_fixture(&mut server, "fixture_preflight", &[], &[
            json!({"op":"put_function","id":"f","signature":"(a: I32) -> I32",
                "canonical_body":"{ return a; }","provided_contract":{"local":"plain"}}),
        ]);
        match case {
            "layout" => { program.tables.insert("not_a_table".into(), Rows::new()); }
            "oversize" => {
                let row = program.tables.get_mut("contracts").unwrap().values_mut().next().unwrap();
                row["user_request_texts"] = json!(["z".repeat(1 << 20)]);
            }
            "missing" => {
                program.manifest.dependencies.insert("gone".into(), "1".into());
                let catalog = BTreeMap::from([(snapshot_id(&program).unwrap(), program.clone())]);
                let err = scope_closure(&catalog, catalog.iter().collect(), None).unwrap_err();
                assert_eq!(err.message, "unavailable gone at 1");
            }
            "ambiguous" => {
                let provider = author_fixture(&mut server, "duplicate", &[], &[]);
                server.state.snapshots.insert("a".repeat(64), provider.clone());
                server.state.snapshots.insert("b".repeat(64), provider);
                program.manifest.dependencies.insert("duplicate".into(), "1".into());
            }
            "versions" => program.tables.get_mut("versions").unwrap().clear(),
            "unsafe_name" => program.name = "bad@name".into(),
            "import" => {
                program.tables.entry("imports".into()).or_default()
                    .insert("a".repeat(64), json!({"import_hash":"wrong"}));
            }
            "body" => {
                program.tables.get_mut("functions").unwrap().values_mut().next().unwrap()
                    .as_object_mut().unwrap().remove("canonical_body");
            }
            "metadata" | "identity" => {}
            _ => unreachable!(),
        }
        let id = snapshot_id(&program).unwrap();
        match case {
            "identity" => { server.state.snapshots.insert("f".repeat(64), program); }
            "metadata" | "unsafe_name" => { server.state.snapshots.insert(id, program); }
            _ => { publish_crafted_fixture(&mut server, program); }
        }
        seal_fixture(&server);
        let state = file_digest(&server.root.join("state.json"));
        drop(server);
        let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
        assert!(error.message.contains(expected), "{case}: {error}");
        assert_nothing_written(directory.path(), &state);
    }
}

#[test]
fn merged_imports_preserve_both_providers_and_validate_the_exact_foreign_mapping() {
    use llmlang_spg::unified_imports::{migrate_foreign_body, migrate_v17_imports};
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let program = author_fixture(&mut server, "fixture_collapse", &[], &[
        json!({"op":"put_import","id":"linux","provider":{
            "abi":LINUX_ABI,"library":"support","linkage":"static_archive"}}),
        json!({"op":"put_import","id":"mac","provider":{
            "abi":MACOS_ABI,"library":"support","linkage":"static_archive"}}),
        json!({"op":"put_function","id":"f","signature":"(a: I32) -> I32",
            "canonical_body":{"foreign":{"import":{"local":"linux"},"symbol":"worker"}},
            "arch":"x86_64","os":"linux","provided_contract":{"local":"plain"}}),
    ]);
    let providers = &program.tables["imports"];
    let mut migrated = migrate_v17_imports(
        &program.manifest, providers, &BTreeMap::new(), &BTreeMap::new(),
    ).unwrap();
    assert_eq!(migrated.imports.len(), 1);
    assert_eq!(migrated.legacy_native_keys.len(), 2);
    let row = program.tables["functions"].values().next().unwrap();
    let mut wrong = row.clone();
    wrong["arch"] = json!("aarch64");
    wrong["os"] = json!("macos");
    let error = migrate_foreign_body(&program.manifest, providers, &migrated, &wrong).unwrap_err();
    assert!(error.to_string().contains("historical foreign ABI does not match exact function target"));
    let key = row["canonical_body"]["foreign"]["import_hash"].as_str().unwrap();
    migrated.legacy_native_keys.get_mut(key).unwrap().0 = "other".into();
    let error = migrate_foreign_body(&program.manifest, providers, &migrated, row).unwrap_err();
    assert!(error.to_string().contains("incompatible historical native import mapping"));
    let mut manifest = program.manifest.clone();
    manifest.dependencies.insert("provider".into(), "1".into());
    let versions = BTreeMap::from([(("provider".into(), "1".into()), String::new())]);
    assert!(migrate_v17_imports(&manifest, providers, &versions, &BTreeMap::new()).is_err());
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    drop(server);
    Server::migrate_unified_copy(directory.path(), Some(&linux_evidence()), None).unwrap();
    let mapping: Value = read_object(&directory.path().join(MAPPING_FILE)).unwrap();
    let slots = mapping["packages"][0]["imports"].as_array().unwrap();
    assert_eq!(slots.len(), 2);
    assert_eq!(slots[0]["new_key"], slots[1]["new_key"]);
    assert_ne!(slots[0]["old_key"], slots[1]["old_key"]);
}

#[test]
fn an_invalid_export_refuses_before_publication() {
    let directory = private_state_directory();
    let (old_id, _, _) = bodies_fixture(directory.path());
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let mut package = server.state.snapshots.remove(&old_id).unwrap();
    let export = package.tables.get_mut("exports").unwrap().values_mut().next().unwrap();
    export["declaration"]["abi"] = json!("invalid");
    publish_crafted_fixture(&mut server, package);
    seal_fixture(&server);
    let digest = file_digest(&server.root.join("state.json"));
    drop(server);
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert!(error.message.contains("unsupported C export ABI"), "{error}");
    assert_nothing_written(directory.path(), &digest);
}

#[test]
fn offline_migration_recovers_every_swap_and_cleanup_boundary() {
    for (step, installed) in [
        ("migration-staged", false), ("migration-journal", false),
        ("migration-previous", true), ("packages", true), ("state.pb", true),
        (MAPPING_FILE, true), ("migration-state-retired", true), ("migration-retired", true),
        ("migration-clean", true), ("migration-complete", true),
    ] {
        let directory = private_state_directory();
        let root = directory.path();
        let (builtin, provider, consumer, _, state) = chain_fixture(root);
        let historical = historical_digests(root);
        crate::transaction_tests::interrupt(root, step, Value::Null);

        if !matches!(step, "migration-staged" | "migration-complete") {
            let error = Server::open_with_store(root, StateStore::Json).err().unwrap();
            assert!(error.message.contains("unfinished migration journal"), "{step}: {error}");
        }
        // Inspect the recovered generation before S2 can start another
        // conversion and obscure the outcome of the interrupted one.
        let recovered = Server::open_state_with_migration(root, StateStore::Json, true).unwrap();
        assert_eq!(historical_digests(root), historical, "{step}");
        assert!(!root.join(JOURNAL_FILE).exists());
        assert!(!root.join("packages.previous").exists());
        for id in [&builtin, &provider, &consumer] {
            assert!(!recovered.state.snapshots[id].unified);
        }
        if installed {
            assert!(!root.join(STAGING_DIR).exists(), "{step}");
            let mapping: Value = read_object(&root.join(MAPPING_FILE)).unwrap();
            let records = mapping["packages"].as_array().unwrap();
            assert_eq!(records.len(), 3);
            for record in records {
                let key = unified_key(record["package"].as_str().unwrap());
                let program = &recovered.state.snapshots[&key];
                assert!(program.unified);
                assert_eq!(Server::unified_version_hash(program).unwrap(), record["new_version_hash"]);
                assert_eq!(program.publication_inputs().unwrap()["imports"], record["import_pins"]);
                let path = root.join(record["package_path"].as_str().unwrap());
                let (disk, loaded_key) = Server::load_snapshot(&path).unwrap();
                assert_eq!(loaded_key, key);
                assert!(disk.same_publication(program));
            }
        } else {
            assert_eq!(file_digest(&root.join("state.json")), state);
            assert!(!root.join(MAPPING_FILE).exists());
            assert!(recovered.state.snapshots.values().all(|program| !program.unified));
        }
        drop(recovered);
        let report = Server::migrate_unified_copy(root, None, None).unwrap();
        let field = if installed { "reused" } else { "converted" };
        assert_eq!(report[field].as_array().unwrap().len(), 3, "{step}: {report}");
        assert!(!root.join(STAGING_DIR).exists());
        assert_eq!(historical_digests(root), historical);
        let server = Server::open_with_store(root, StateStore::Json).unwrap();
        assert_eq!(server.state.snapshots.len(), 9);
    }
}

#[test]
fn installed_prefix_must_match_before_replaying_the_staged_suffix() {
    let directory = private_state_directory();
    let root = directory.path();
    chain_fixture(root);
    crate::transaction_tests::interrupt(root, "packages", Value::Null);
    let installed = root.join("packages/fixture_provider/@unified/package.pb");
    let original = fs::read(&installed).unwrap();
    let state = file_digest(&root.join("state.json"));
    let staging = root.join(STAGING_DIR);
    let staged = digest_tree(&staging);
    fs::write(&installed, b"changed").unwrap();
    let error = Server::migrate_unified_copy(root, None, None).unwrap_err();
    assert!(error.message.contains("migration artifact digest mismatch: packages"), "{error}");
    assert_eq!(file_digest(&root.join("state.json")), state);
    assert_eq!(digest_tree(&staging), staged);
    assert!(root.join(JOURNAL_FILE).is_file() && root.join("packages.previous").is_dir());
    assert!(!root.join(MAPPING_FILE).exists());
    fs::write(&installed, original).unwrap();
    let report = Server::migrate_unified_copy(root, None, None).unwrap();
    assert_eq!(report["reused"].as_array().unwrap().len(), 3);
}
