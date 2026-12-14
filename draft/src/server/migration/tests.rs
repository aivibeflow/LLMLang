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

/// Author a historical fixture package through the production workspace API:
/// a label, optional dependency pins, one contract, and the supplied extra
/// operations (constants, imports, functions).
fn author_fixture(
    server: &mut Server,
    name: &str,
    dependencies: &[(&str, &str)],
    operations: &[Value],
) -> Program {
    let workspace = server
        .call("create_package", json!({"name": name, "language_version": EDITION}))
        .unwrap();
    let id = workspace["workspace_id"].as_str().unwrap().to_owned();
    let mut ops = vec![json!({"op": "set_version", "version": "1", "expected_version": null})];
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
    let id = snapshot_id(&program).unwrap();
    let path = server.package_path(&program).unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    llmlang_spg::save(&path, &program.package(), SaveOptions { write_text_dump: false }).unwrap();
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

fn seal_fixture(server: &Server) {
    write_atomic(&server.root.join("state.json"), &server.state).unwrap();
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
    let state = file_digest(&directory.join("state.json"));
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

    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let converted = report["converted"].as_array().unwrap();
    assert_eq!(converted.len(), 3, "{report}");
    let builtin_new = report["snapshot_ids"][&builtin_id].as_str().unwrap().to_owned();
    let provider_new = report["snapshot_ids"][&provider_id].as_str().unwrap().to_owned();
    let consumer_new = report["snapshot_ids"][&consumer_id].as_str().unwrap().to_owned();
    assert_ne!(builtin_new, builtin_id);
    assert_ne!(provider_new, provider_id);
    assert_ne!(consumer_new, consumer_id);

    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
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
    // The mapping records every converted snapshot with its old and new
    // identities and the provenance of every version.
    let mapping: Value = read_json(&directory.path().join(MAPPING_FILE)).unwrap();
    assert_eq!(mapping["kind"], MAPPING_KIND);
    assert_eq!(mapping["algorithm"], ALGORITHM_TAG);
    let records = mapping["packages"].as_array().unwrap();
    assert_eq!(records.len(), 3);
    let consumer_record = records
        .iter()
        .find(|record| record["package"] == "fixture_consumer")
        .unwrap();
    assert_eq!(consumer_record["old_snapshot_id"], consumer_id);
    assert_eq!(consumer_record["new_snapshot_id"], consumer_new.as_str());
    assert_eq!(
        consumer_record["pre_verification_snapshot_id"],
        consumer_new.as_str()
    );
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
/// version labels carry identical content, so both convert into one unified
/// snapshot — the label is not a VersionHash or Snapshot ID input, one
/// content-addressed version is produced, neither label appears in the
/// stamped manifest, and the mapping records both historical identities
/// beside the one conversion whose destination the second record reuses.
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
    // One unified output: both historical identities map to the same
    // snapshot (the outputs coalesce; the second record reuses the written
    // destination).
    assert_eq!(report["converted"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(report["reused"].as_array().unwrap().len(), 1, "{report}");
    let new_id = report["snapshot_ids"][&first_id].as_str().unwrap().to_owned();
    assert_eq!(
        report["snapshot_ids"][&second_id].as_str().unwrap(),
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
    let mapping: Value = read_json(&directory.path().join(MAPPING_FILE)).unwrap();
    let records = mapping["packages"].as_array().unwrap();
    assert_eq!(records.len(), 2, "{mapping}");
    assert_eq!(records[0]["new_snapshot_id"], json!(new_id));
    assert_eq!(records[1]["new_snapshot_id"], json!(new_id));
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

#[test]
fn a_second_run_reuses_the_converted_snapshots() {
    let directory = private_state_directory();
    let (builtin_id, provider_id, consumer_id, _import, _state) = chain_fixture(directory.path());
    let first = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let second = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    assert_eq!(second["reused"].as_array().unwrap().len(), 3, "{second}");
    assert_eq!(second["converted"].as_array().unwrap().len(), 0);
    assert_eq!(first["snapshot_ids"], second["snapshot_ids"]);
    // The mapping stays deterministic across the repetition (RF-46 compares
    // the re-derived values with the stored records).
    let mapping_before: Value = read_json(&directory.path().join(MAPPING_FILE)).unwrap();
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
        fs::read(first_dir.path().join("state.json")).unwrap(),
        fs::read(second_dir.path().join("state.json")).unwrap()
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

    // RF-02: a non-JSON state store.
    let directory = private_state_directory();
    write_atomic(&directory.path().join("state.sqlite3"), &json!({})).unwrap();
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(error.message, "state migration requires the json state store");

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
    write_atomic(
        &directory.path().join(JOURNAL_FILE),
        &json!({"kind": JOURNAL_KIND, "staging": STAGING_DIR}),
    )
    .unwrap();
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    assert_eq!(report["converted"].as_array().unwrap().len(), 3);
    assert!(!directory.path().join(JOURNAL_FILE).exists());
    assert!(!staging.exists());

    // AT-11: a directory that still carries a journal is not opened.
    write_atomic(
        &directory.path().join(JOURNAL_FILE),
        &json!({"kind": JOURNAL_KIND, "staging": STAGING_DIR}),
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
    write_atomic(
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
    fs::copy(
        directory.path().join("state.json"),
        staging.join("state.json"),
    )
    .unwrap();
    fs::rename(
        directory.path().join("packages"),
        directory.path().join("packages.previous"),
    )
    .unwrap();
    write_atomic(
        &directory.path().join(JOURNAL_FILE),
        &json!({"kind": JOURNAL_KIND, "staging": STAGING_DIR}),
    )
    .unwrap();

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
    // The provider an earlier run already migrated: a unified snapshot with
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
    let state = file_digest(&server.root.join("state.json"));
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
fn a_cross_edition_stored_provider_refuses() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // A unified provider of another edition, published under the alias label
    // the historical consumer still pins.
    let provider = author_unified_fixture(&mut server, "fixture_provider", SIMD, "1");
    let provider_hash = Server::unified_version_hash(&provider).unwrap().to_owned();
    publish_fixture(&mut server, provider);
    // The apply path rejects a cross-edition pin for an unregistered pair,
    // so the archived manifest gains it after authoring.
    let mut consumer = author_fixture(&mut server, "fixture_consumer", &[], &[]);
    consumer
        .manifest
        .dependencies
        .insert("fixture_provider".into(), "1".into());
    publish_fixture(&mut server, consumer);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);

    // The stored mapping of the earlier run supplies the verified version.
    write_atomic(
        &directory.path().join(MAPPING_FILE),
        &json!({
            "kind": MAPPING_KIND,
            "algorithm": ALGORITHM_TAG,
            "evidence_digest": format!("{:x}", Sha256::digest([])),
            "packages": [{
                "package": "fixture_provider",
                "language_version": SIMD,
                "old_version_label": "1",
                "new_version_hash": provider_hash,
                "old_snapshot_id": "0".repeat(64),
            }],
        }),
    )
    .unwrap();
    // D-6 (RF-18): the provider's edition differs and the registered
    // system-package exception does not cover the pair.
    let error = Server::migrate_unified_copy(
        directory.path(),
        None,
        Some(&[("fixture_consumer".to_owned(), "1".to_owned())]),
    )
    .unwrap_err();
    assert_eq!(
        error.message,
        "cross-edition provider fixture_provider at 1: the system-package exception is keyed by historical labels"
    );
    // The stored mapping is this run's input, not its output: the state file
    // is the only thing a refusal must leave untouched.
    let current = file_digest(&directory.path().join("state.json"));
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
    let new_id = report["converted"].as_array().unwrap()[0]
        .as_str()
        .unwrap()
        .to_owned();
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
    let mapping: Value = read_json(&directory.path().join(MAPPING_FILE)).unwrap();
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
    let mapping: Value = read_json(&directory.path().join(MAPPING_FILE)).unwrap();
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
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    let (program, rebodied_impl) =
        rebody_fixture(package, &old_impl, "{ return 1.0; }".to_owned(), ("", ""));
    publish_fixture(&mut server, program);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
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
fn migrates_local_source_bodies_into_the_canonical_ast() {
    let directory = private_state_directory();
    let (old_id, old_impls, scoped_old) = bodies_fixture(directory.path());
    let double_old = old_impls["double"].clone();
    let guarded_old = old_impls["guarded"].clone();

    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let converted = report["converted"].as_array().unwrap();
    assert_eq!(converted.len(), 1, "{report}");
    let new_id = converted[0].as_str().unwrap().to_owned();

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

    // U-FN-6 and BD-8: the unified rows carry the canonical AST envelope —
    // never source text — and every row re-derives as a SemanticFunction
    // under the unified identity formulas.
    let functions = &program.tables["functions"];
    assert_eq!(functions.len(), 4, "{functions:?}");
    for (key, row) in functions {
        assert!(row["canonical_body"].is_object(), "{key}");
        assert_eq!(row["canonical_body"]["encoding_version"], json!(1));
        assert!(row["canonical_body"].get("foreign").is_none());
        let stored = llmlang_spg::semantic_identity::SemanticFunction::from_row(key, row).unwrap();
        assert_eq!(stored.body_hash, row["body_hash"]);
    }
    // The projected arithmetic body: the scalar surface of the row's own
    // signature.
    let double_new = &functions[&mapping_impl(directory.path(), &double_old)];
    assert_eq!(double_new["canonical_body"]["body"]["parameters"], json!(["i32"]));
    assert_eq!(double_new["canonical_body"]["body"]["result"], json!("i32"));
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
    for old in old_impls.values() {
        for (table, rows) in &program.tables {
            assert!(
                !rows.contains_key(old)
                    && !rows.values().any(|row| retained_impl_reference(row, old)),
                "historical identity {old} retained in {table}"
            );
        }
    }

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
    // implementations beside the kept interface identity, the export row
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
    let mapping: Value = read_json(&directory.path().join(MAPPING_FILE)).unwrap();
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
    let mapping: Value = read_json(&directory.join(MAPPING_FILE)).unwrap();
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
    // bodies to byte-identical unified snapshots, so the BodyHash of every
    // projected body is byte-identical across runs (INV-4, DT-4).
    let first_dir = private_state_directory();
    let second_dir = private_state_directory();
    for directory in [first_dir.path(), second_dir.path()] {
        bodies_fixture(directory);
        Server::migrate_unified_copy(directory, None, None).unwrap();
    }
    assert_eq!(
        fs::read(first_dir.path().join("state.json")).unwrap(),
        fs::read(second_dir.path().join("state.json")).unwrap()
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
    let _ = &old_impl;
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
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    // Two source spellings of one body: the canonical AST normalizes binding
    // spellings, so both historical rows project to one BodyHash and one
    // ImplHash under the same signature, contract and scope.
    let package = author_fixture(&mut server, "fixture_collapse", &[], &[
        json!({"op": "put_function", "id": "first", "signature": "(a: I64) -> I64",
               "canonical_body": "{ let x = a; return x; }",
               "provided_contract": {"local": "plain"}}),
        json!({"op": "put_function", "id": "second", "signature": "(a: I64) -> I64",
               "canonical_body": "{ let y = a; return y; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impls: Vec<String> = package.tables["functions"].keys().cloned().collect();
    assert_eq!(old_impls.len(), 2);
    publish_fixture(&mut server, package);
    seal_fixture(&server);
    drop(server);
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let new_id = report["converted"].as_array().unwrap()[0].as_str().unwrap().to_owned();
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let functions = &reopened.state.snapshots[&new_id].tables["functions"];
    // ID-5: the two rows map to one new ImplHash with identical payloads.
    assert_eq!(functions.len(), 1, "{functions:?}");
    let (new_impl, row) = functions.iter().next().unwrap();
    assert!(old_impls.iter().all(|old| *old != *new_impl));
    let mapping: Value = read_json(&directory.path().join(MAPPING_FILE)).unwrap();
    let records = mapping["packages"][0]["functions"].as_array().unwrap();
    assert_eq!(records.len(), 2);
    assert!(records.iter().all(|record| record["new_impl_hash"] == new_impl.as_str()));
    assert!(records.iter().all(|record| record["new_body_hash"] == row["body_hash"]));
    let mapped_old: Vec<&Value> = records.iter().map(|record| &record["old_impl_hash"]).collect();
    for old in &old_impls {
        assert!(mapped_old.contains(&&json!(old)), "{old}");
    }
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
    // body derives its call obligation. The item 118 verification gate
    // (RF-48) is the only remaining refusal: an unmapped pin would refuse
    // earlier with its own diagnostic.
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
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let new_id = report["converted"].as_array().unwrap()[0].as_str().unwrap().to_owned();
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
    let mapping: Value = read_json(&directory.path().join(MAPPING_FILE)).unwrap();
    let record = &mapping["packages"][0]["functions"][0];
    assert_eq!(record["old_impl_hash"], old_impl);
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
        "abi_proofs": [],
    });
    // The evidence is consumed through the materialized identity: the run
    // passes the RF-07 scope match and the RF-20 linkage gate, materializes
    // the inline import (IM-6) and maps its policy (IM-5) — the S5 IMPORTS
    // conversion completes before S7, whose FG-4 gate classifies the
    // recorded signature with the explicit foreign ABI attributes (owner
    // decision of 2026-12-15), so the declaration converts with its
    // recorded rules carried in the immutable CONTRACT_RULES table.
    let report = Server::migrate_unified_copy(directory.path(), Some(&evidence), None).unwrap();
    let new_id = report["converted"].as_array().unwrap()[0].as_str().unwrap().to_owned();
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
    // FG-4 (D-4): the proof classifies the recorded signature on the
    // historical provider ABI with the exact inputs the unified build
    // re-derives, so callingConvention=C is lossless and the declaration
    // converts.
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let new_id = report["converted"].as_array().unwrap()[0].as_str().unwrap().to_owned();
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
    // The converted snapshot re-derives through the production identity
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
        "abi_proofs": [],
    });
    // The proven shared linkage maps the slot policy (IM-5) and the FG-4
    // proof classifies the signature on macos-aarch64-c, so the declaration
    // converts into the shared_library_only envelope.
    let report = Server::migrate_unified_copy(directory.path(), Some(&evidence), None).unwrap();
    let new_id = report["converted"].as_array().unwrap()[0].as_str().unwrap().to_owned();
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
            "abi_proofs": [],
        })),
        None,
    )
    .unwrap();
    let new_id = report["converted"].as_array().unwrap()[0].as_str().unwrap().to_owned();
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
    let mapping: Value = read_json(&reopened.root.join(MAPPING_FILE)).unwrap();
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
        format!("unresolved function signature {signature_hash}"),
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
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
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
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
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
    let report = Server::migrate_unified_copy(directory.path(), None, None).unwrap();
    let new_id = report["converted"].as_array().unwrap()[0].as_str().unwrap().to_owned();
    let mapping: Value = read_json(&directory.path().join(MAPPING_FILE)).unwrap();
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
            "snapshot_id": new_id, "target": "linux-x86_64", "artifact_kind": "c_shared",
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
/// row keeps its `(interface_hash, arch, os)` key and carries the recomputed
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
    let new_id = report["converted"][0].as_str().unwrap().to_owned();
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let historical = &reopened.state.snapshots[&old_id];
    let program = &reopened.state.snapshots[&new_id];
    let version_hash = Server::unified_version_hash(program).unwrap().to_owned();
    let manifest: llmlang_spg::selected_manifest::SelectedManifest =
        serde_json::from_value(
            program.tables["versions"][&version_hash]["selected_manifest"].clone(),
        )
        .unwrap();

    // SB-1: the stamped BINDINGS row keeps its key columns and carries the
    // new VersionHash beside the mapped implementation.
    let interface = historical.tables["bindings"]
        .values()
        .next()
        .unwrap()["interface_hash"]
        .as_str()
        .unwrap()
        .to_owned();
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
    // historical publication selection — the binding tuple with its kept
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
        let new_id = report["snapshot_ids"][old_id].as_str().unwrap().to_owned();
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
    let consumer_new = report["snapshot_ids"][&consumer_id].as_str().unwrap();
    let consumer = &reopened.state.snapshots[consumer_new];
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

/// The shipped builtin package (plan item 123): the offline JSON store is
/// synthesized by the reproducible production procedure — a fresh JSON-store
/// server imports the checked-in package, stages its saved package directory
/// beside the sealed state the way an offline copy holds it, and
/// `migrate_unified_copy` runs over the copy (the same conversion the
/// `llmlang-server --migrate-unified-copy` command performs). All four
/// stored bodies are raw compiler-primitive wrappers (`builtin__syscall`,
/// `builtin__trap`, the two libc errno slots) outside the canonical AST
/// families by profile: the syscall signature carries the non-scalar
/// `AbiResult` result surface, the trap carries `Never`, the errno slots
/// carry `CMutPtr<I32>`, and the bodies are tail calls to raw primitives
/// for which the admitted projection has no form — the registered
/// `primitive_call` node admits float and Boolean outcomes only, and the
/// scalar statement surface admits let, return and if (BD-5, RF-32). The
/// refusal aborts the run with nothing written (INV-3) and the historical
/// snapshot stays beside the empty mapping (INV-1). The primitive-call
/// surface of the canonical AST is plan item 122 and the profile
/// specification boundary, not a migration decision.
#[test]
fn the_shipped_builtin_refuses_at_its_primitive_surface() {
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
    let state = file_digest(&server.root.join("state.json"));
    drop(server);

    // RF-32 (BD-5): the syscall wrapper converts first in the OR-7 order and
    // refuses at its non-scalar `AbiResult` result surface — no partial
    // conversion, no opaque fallback node and no lowering bridge.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!(
            "function {syscall_old} uses the AbiResult type surface, which the canonical AST does not admit"
        ),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
    // INV-1: the historical snapshot is carried unchanged beside the state.
    let reopened = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    assert!(reopened.state.snapshots.contains_key(&old_id));
}

/// The shipped darwin_io package (plan item 125): the offline JSON store is
/// synthesized by the same reproducible production procedure as the builtin
/// fixture — a fresh JSON-store server imports the checked-in package, stages
/// its saved package directory beside the sealed state, and
/// `migrate_unified_copy` runs over the copy with the evidence document that
/// records the owner decision of 2026-12-15: the historical `System` import
/// is a shared library, so the `system_linkages` witness maps the slot policy
/// (IM-5) with the owner decision as its provenance; the witness cites the
/// migration inventory that records the import row, and its digest is the
/// recorded provenance source (EV-4). By the second owner decision of
/// 2026-12-15 the recorded foreign contract rules are consumed from the
/// provided contract by the unified admission and build exactly like the
/// historical path, so all ten foreign declarations convert: the seven
/// declarations whose provided contracts record a foreign surface prove
/// through the FG-4 gate over their recorded ABI attributes — `open` and the
/// three-argument `fcntl` carry the `acquire_descriptor` ownership effect
/// beside explicit `pointerOnly`/`variadicAfter` call ABI options, `read`
/// carries `read_prefix`, `close` carries `close_descriptor` (four
/// `foreign_effect` rules), and the two-argument `fcntl`, `stat` and `fstat`
/// carry explicit call ABI options (three further `foreign_abi` rules) —
/// while the three declarations whose provided contracts record no foreign
/// surface (`lseek`, `write`, `__error`) prove on the default attributes
/// through the 051-052 model on `macos-aarch64-c`
/// (`prove_foreign_abi_compatibility`: the scalar and borrowed-slice
/// parameters of `lseek` and `write` classify, and the `CMutPtr<I32>` result
/// of `__error` classifies as one integer word). The rules stay in the
/// immutable CONTRACT_RULES table (ID-6) of the converted package, the
/// signature hashes and provided contracts are kept, and the converted
/// package publishes: the S11 to S13 admission — the publication stamp, the
/// publication closure and the unified validation — validates every
/// converted declaration together with its recorded rules.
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
        "abi_proofs": [],
    });

    // The per-declaration FG-4 account over the recorded rows: every
    // declaration proves — the seven ruled ones with their recorded ABI
    // attributes, the three unruled ones with the defaults. The recorded
    // surfaces stay readable from the immutable CONTRACT_RULES table.
    let mut proved = Vec::new();
    let mut effects: Vec<String> = Vec::new();
    let mut attributes: Vec<String> = Vec::new();
    for (_, row) in &old_program.tables["functions"] {
        let symbol = row["canonical_body"]["foreign"]["symbol"]
            .as_str()
            .unwrap()
            .to_owned();
        let provided = row["provided_contract_hash"].as_str().unwrap();
        let (effect, call_abi) =
            foreign_contract_rules(&old_program.tables["contract_rules"], provided).unwrap();
        let signature_hash = row["function_signature_hash"].as_str().unwrap();
        let text = old_program.tables["function_signatures"][signature_hash]
            ["function_signature_content"]
            .as_str()
            .unwrap();
        let signature = llmlang_spg::resolve_function_signature(
            &old_program.manifest,
            signature_hash,
            text,
        )
        .unwrap();
        let parameters: Vec<Value> = signature.typed["parameters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|parameter| parameter["type"].clone())
            .collect();
        let scope = llmlang_spg::target_scope(row).unwrap();
        llmlang_spg::unified_imports::prove_foreign_abi_compatibility(
            MACOS_ABI,
            scope,
            &old_program.manifest.language_version,
            &parameters,
            &signature.typed["result"],
            call_abi.as_ref(),
        )
        .unwrap();
        proved.push(symbol.clone());
        if effect.is_some() {
            effects.push(symbol.clone());
        }
        if call_abi.is_some() {
            attributes.push(symbol);
        }
    }
    assert_eq!(proved.len(), 10, "every declaration proves");
    effects.sort();
    attributes.sort();
    assert_eq!(effects, ["close", "fcntl", "open", "read"], "the effect surfaces");
    assert_eq!(
        attributes,
        ["fcntl", "fcntl", "fstat", "open", "stat"],
        "the explicit call ABI surfaces"
    );

    // The S5 linkage gate passes with the owner-decision witness, all ten
    // declarations convert, and the converted package publishes.
    let migrated =
        Server::migrate_unified_copy(directory.path(), Some(&evidence), None).unwrap();
    let new_id = migrated["snapshot_ids"][&old_id].as_str().unwrap().to_owned();
    assert_eq!(
        migrated["converted"].as_array().unwrap(),
        json!([new_id.clone()]).as_array().unwrap(),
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
    for (_, row) in &old_program.tables["functions"] {
        let symbol = row["canonical_body"]["foreign"]["symbol"].as_str().unwrap();
        let signature_hash = row["function_signature_hash"].as_str().unwrap();
        let provided = row["provided_contract_hash"].as_str().unwrap();
        let (old_effect, old_call_abi) =
            foreign_contract_rules(&old_program.tables["contract_rules"], provided).unwrap();
        let new_row = unified_program.tables["functions"]
            .values()
            .find(|row| row["function_signature_hash"].as_str() == Some(signature_hash))
            .unwrap_or_else(|| panic!("no converted row for {symbol}"));
        assert_eq!(new_row["provided_contract_hash"].as_str().unwrap(), provided);
        let body = &new_row["canonical_body"];
        assert_eq!(body["encoding_version"], 1, "{body}");
        assert_eq!(body["foreign"]["symbol"].as_str().unwrap(), symbol);
        assert_eq!(body["foreign"]["library"].as_str().unwrap(), "System");
        assert_eq!(body["foreign"]["type"].as_str().unwrap(), "shared_library_only");
        assert_eq!(body["foreign"]["callingConvention"].as_str().unwrap(), "C");
        assert!(body["foreign"].get("import_hash").is_none(), "{body}");
        let (new_effect, new_call_abi) =
            foreign_contract_rules(&unified_program.tables["contract_rules"], provided).unwrap();
        assert_eq!((new_effect, new_call_abi), (old_effect, old_call_abi), "{symbol}");
    }
    // The mapping record marks every transferred surface.
    let mapping: Value = read_json(&reopened.root.join(MAPPING_FILE)).unwrap();
    let records = mapping["packages"][0]["functions"].as_array().unwrap();
    assert_eq!(records.len(), 10, "{mapping}");
    let transferred: Vec<&str> = records
        .iter()
        .filter(|record| record["foreign_effect"].is_null() && record["foreign_abi"].is_null())
        .map(|record| record["symbol"].as_str().unwrap())
        .collect();
    assert_eq!(transferred.len(), 3, "the unruled declarations record no surface");
}
