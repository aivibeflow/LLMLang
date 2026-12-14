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
        json!({"op": "put_function", "id": "double", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a + a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    publish_fixture(&mut server, package);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!("function {old_impl} uses the stored source body, which the canonical AST does not admit"),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn a_plain_function_body_refuses_at_the_projection_gate() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_fn", &[], &[
        json!({"op": "put_function", "id": "double", "signature": "(a: I32) -> I32",
               "canonical_body": "{ return a + a; }",
               "provided_contract": {"local": "plain"}}),
    ]);
    let old_impl = package.tables["functions"].keys().next().unwrap().clone();
    publish_fixture(&mut server, package);
    seal_fixture(&server);
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // RF-32 (D-2): the canonical AST projection is the plan item 112
    // integration; the stored source body admits no construct yet.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        format!("function {old_impl} uses the stored source body, which the canonical AST does not admit")
    );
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
fn an_inline_c_import_materializes_and_refuses_at_the_abi_gate() {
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
    let state = file_digest(&server.root.join("state.json"));
    drop(server);
    // IM-6 materializes the lossless baseline form; FG-4 (D-4) keeps the ABI
    // proof gate closed until the plan item 111 integration.
    let error = Server::migrate_unified_copy(directory.path(), None, None).unwrap_err();
    assert_eq!(
        error.message,
        "no ABI proof for linux-x86_64-sysv: callingConvention cannot be derived"
    );
    assert_nothing_written(directory.path(), &state);
}

#[test]
fn v15_inline_c_import_maps_the_witness_policy_before_the_body_refusal() {
    let directory = private_state_directory();
    let mut server = Server::open_with_store(directory.path(), StateStore::Json).unwrap();
    let package = author_fixture(&mut server, "fixture_c_sys", &[], &[
        json!({"op": "put_function", "id": "reader", "signature": "(a: I32) -> I32",
               "arch": "aarch64", "os": "macos",
               "c_import": {"abi": MACOS_ABI, "symbol": "open", "linkage": "system_library",
                            "library": "System"},
               "provided_contract": {"local": "plain"}}),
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
    let state = file_digest(&server.root.join("state.json"));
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
    // conversion completes before the S7 body refusal (RF-30, D-4) — and the
    // refused body publishes nothing.
    let error = Server::migrate_unified_copy(directory.path(), Some(&evidence), None).unwrap_err();
    assert_eq!(
        error.message,
        format!("no ABI proof for {MACOS_ABI}: callingConvention cannot be derived"),
        "{error}"
    );
    assert_nothing_written(directory.path(), &state);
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
