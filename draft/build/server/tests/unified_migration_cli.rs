//! Development rehearsal through the offline CLI, including repeat conversion.
use llmlang_server::{Server, StateStore};
use llmlang_spg::{
    decode_object, selected_manifest::SelectedManifest, CALLABLE_EFFECTS_LANGUAGE_VERSION,
};
use serde_json::{json, Value};
use std::{fs, process::Command};

#[test]
fn offline_cli_reports_exact_inputs_and_persists_protobuf() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("state");
    let mut server = Server::open_with_store(&root, StateStore::Json).unwrap();
    let draft = server
        .call(
            "create_package",
            json!({
                "name": "cli_fixture", "language_version": CALLABLE_EFFECTS_LANGUAGE_VERSION,
            }),
        )
        .unwrap();
    let changes = server
        .call(
            "apply_change_set",
            json!({
                "workspace_id": draft["workspace_id"], "expected_revision": 0,
                "idempotency_key": "cli-fixture",
                "operations": [
                    {"op": "set_version", "version": "1", "expected_version": null},
                    {"op": "put_constant", "id": "answer", "name": "cli_fixture.answer",
                     "type": "I64", "value": "42"}
                ],
            }),
        )
        .unwrap();
    let original = server
        .call(
            "commit_workspace",
            json!({
                "workspace_id": draft["workspace_id"], "expected_revision": changes["revision"],
            }),
        )
        .unwrap();
    let source = original["snapshot_id"].as_str().unwrap();
    drop(server);

    let metadata = root.join("packages/cli_fixture/1/package.json");
    let untouched = fs::read(&metadata).unwrap();
    let migrate = || {
        Command::new(env!("CARGO_BIN_EXE_llmlang-server"))
            .args([
                "--migrate-unified-copy",
                "--state-store",
                "file",
                "--state-dir",
            ])
            .arg(&root)
            .args(["--migration-scope", "cli_fixture@1"])
            .output()
            .unwrap()
    };
    let run = || -> Value {
        let output = migrate();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let first = run();
    let live = root.join("packages/cli_fixture/@unified");
    let package = llmlang_spg::load(
        &live,
        &[CALLABLE_EFFECTS_LANGUAGE_VERSION],
        Default::default(),
    )
    .unwrap();
    let selected: SelectedManifest = serde_json::from_value(
        package.tables["versions"].values().next().unwrap()["selected_manifest"].clone(),
    )
    .unwrap();
    let version = selected.version_hash().unwrap();
    assert_eq!(
        first,
        json!({
            "converted": ["cli_fixture"], "reused": [],
            "publications": {(source): {
                "package": "cli_fixture", "version_hash": version, "imports": {},
            }},
        })
    );
    assert!(fs::read_dir(&live).unwrap().all(|entry| {
        let path = entry.unwrap().path();
        matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("pb" | "dump")
        )
    }));
    let mapping = root.join("migration-mapping.pb");
    let bytes = fs::read(&mapping).unwrap();
    let record = decode_object(&bytes).unwrap();
    assert_eq!(record["packages"][0]["new_version_hash"], version);
    assert_eq!(record["packages"][0]["import_pins"], json!({}));
    assert!(record["packages"][0].get("new_snapshot_id").is_none());
    assert!(record["packages"][0]
        .get("pre_verification_snapshot_id")
        .is_none());
    let repeated = run();
    assert_eq!(repeated["publications"], first["publications"]);
    assert_eq!(repeated["converted"], json!([]));
    assert_eq!(repeated["reused"], json!(["cli_fixture"]));
    assert_eq!(fs::read(&mapping).unwrap(), bytes);

    // Even equivalent JSON cannot be admitted as the stored mapping.
    let state = fs::read(root.join("state.pb")).unwrap();
    fs::write(&mapping, serde_json::to_vec(&record).unwrap()).unwrap();
    assert!(!migrate().status.success());
    assert_eq!(fs::read(root.join("state.pb")).unwrap(), state);
    assert_eq!(fs::read(metadata).unwrap(), untouched);
}
