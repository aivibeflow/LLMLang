//! Process-exit coverage for the live writer.
//! Only the child running one selected test has a checkpoint armed.
use super::*;
use crate::tests::{private_state_directory, publish_unified_provider};
use std::process::Command;

const STEP: &str = "LLMLANG_TEST_TRANSACTION_STEP";
const INPUT: &str = "LLMLANG_TEST_TRANSACTION_INPUT";
const EXIT: i32 = 76;

pub(super) fn exit_after(step: &str) {
    if std::env::var(STEP).as_deref() == Ok(step) {
        std::process::exit(EXIT);
    }
}

pub(super) fn interrupt(root: &Path, step: &str, request: Value) {
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "transaction_tests::unified_replacements_recover_after_process_exit",
        ])
        .env(STEP, step)
        .env(INPUT, json!({"root": root, "request": request}).to_string())
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(EXIT),
        "{step}: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn run_child(input: &str) -> ! {
    let input: Value = serde_json::from_str(input).unwrap();
    let root = Path::new(input["root"].as_str().unwrap());
    let request = &input["request"];
    let store = if request["sqlite"] == true {
        StateStore::Sqlite
    } else {
        StateStore::File
    };
    let mut server = Server::open_with_store(root, store).unwrap();
    server
        .call(request["tool"].as_str().unwrap(), request["args"].clone())
        .unwrap();
    panic!("transaction finished without reaching the requested checkpoint");
}

fn stage_entry_change(server: &mut Server, old: &str) -> Value {
    let workspace = server
        .call("open_workspace", json!({"package_name": "current"}))
        .unwrap();
    let entry = server.state.snapshots[old]
        .selection
        .entry_point
        .clone()
        .unwrap();
    let staged = server.call("apply_change_set", json!({
        "workspace_id": workspace["workspace_id"], "expected_revision": 0,
        "idempotency_key": "replace-entry",
        "operations": [
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "new", "signature": "() -> I32",
             "canonical_body": "{ return 19i32; }", "provided_contract": {"local": "plain"}},
            {"op": "set_entry_point", "implementation": {"local": "new"},
             "expected_implementation": entry}
        ],
    })).unwrap();
    json!({"workspace_id": workspace["workspace_id"], "expected_revision": staged["revision"]})
}

fn imported_candidate(root: &Path) -> (String, PathBuf) {
    let mut source = Server::open(root).unwrap();
    let (id, version) = publish_unified_provider(&mut source, "current", "2", 28);
    let path = source.package_path(&source.state.snapshots[&id]).unwrap();
    (version, path)
}

fn check_generation(server: &Server, expected: &str) {
    let (id, program) = server.active_unified("current").unwrap().unwrap();
    assert_eq!(Server::unified_version_hash(program).unwrap(), expected);
    assert_eq!(server.state.snapshots.len(), 1);
    let live = server.package_path(program).unwrap();
    let (disk, disk_id) = Server::load_snapshot(&live).unwrap();
    assert_eq!(&disk_id, id);
    assert_eq!(disk.package(), program.package());
    assert_eq!(fs::read_dir(live.parent().unwrap()).unwrap().count(), 1);
    assert_eq!(
        server.body_index,
        FunctionIndex::rebuild(&disk.tables["functions"]).unwrap()
    );
    for workspace in server.state.workspaces.values() {
        if let Some(closed) = &workspace.committed {
            assert_eq!(closed, id);
            assert!(workspace.program.same_publication(program));
        }
    }
    assert!(!server.storage.has_pending().unwrap());
    assert!(!server.root.join("pending-package").exists());
}

#[test]
fn unified_replacements_recover_after_process_exit() {
    if let Ok(input) = std::env::var(INPUT) {
        run_child(&input);
    }
    let source = private_state_directory();
    let (imported, path) = imported_candidate(source.path());
    for store in [StateStore::File, StateStore::Sqlite] {
        for tool in ["commit_workspace", "import_package"] {
            for (step, switched) in [
                ("publication-staged", false),
                ("publication-journal", false),
                ("publication-switched", true),
                ("publication-stored", true),
                ("publication-retired", true),
            ] {
                let directory = private_state_directory();
                let root = directory.path();
                let mut server = Server::open_with_store(root, store).unwrap();
                let (old, old_version) = publish_unified_provider(&mut server, "current", "1", 7);
                let commit = stage_entry_change(&mut server, &old);
                let workspace = commit["workspace_id"].as_str().unwrap().to_owned();
                let entry = server.state.workspaces[&workspace]
                    .program
                    .selection
                    .entry_point
                    .clone();
                let importing = tool == "import_package";
                let args = if importing {
                    json!({"path": path, "expected_current": {"version_hash": old_version, "imports":{}}})
                } else {
                    commit
                };
                drop(server);
                interrupt(
                    root,
                    step,
                    json!({
                        "sqlite": store == StateStore::Sqlite, "tool": tool, "args": args,
                    }),
                );

                let live = root.join("packages/current/@unified");
                let (selected, id) = Server::load_snapshot(&live).unwrap();
                let version = Server::unified_version_hash(&selected).unwrap();
                assert_eq!(version != old_version, switched, "{tool} {step}");
                if switched && importing {
                    assert_eq!(version, imported);
                } else if switched {
                    assert_eq!(selected.selection.entry_point, entry);
                }
                if step == "publication-switched" {
                    // A retry on an already running server can still carry
                    // receipts and proofs from before the catalog switch.
                    let mut retry = Server::open_state(root, store).unwrap();
                    assert!(retry.state.snapshots.contains_key(&old));
                    retry
                        .resolution_receipts
                        .lock()
                        .unwrap()
                        .insert(old.clone(), BTreeMap::new());
                    retry
                        .state_compositions
                        .save(old.clone(), std::sync::Arc::new(Value::Null));
                    retry.recover().unwrap();
                    check_generation(&retry, version);
                    assert!(retry.resolution_receipts.lock().unwrap().is_empty());
                    assert!(retry.state_compositions.get(&old).is_none());
                }
                for _ in 0..2 {
                    let mut server = Server::open_with_store(root, store).unwrap();
                    check_generation(&server, version);
                    let draft = &server.state.workspaces[&workspace];
                    assert_eq!(draft.program.selection.entry_point, entry);
                    assert_eq!(
                        draft.committed.as_deref(),
                        (switched && !importing).then_some(id.as_str())
                    );
                    if switched && importing {
                        assert!(draft.superseded);
                        let stale =
                            json!({"workspace_id":workspace, "expected_revision":draft.revision});
                        assert_eq!(
                            server.call("commit_workspace", stale).unwrap_err().code,
                            "Conflict"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_missing_live_directory_keeps_the_pending_replacement() {
    let source = private_state_directory();
    let (imported, path) = imported_candidate(source.path());
    let state = private_state_directory();
    let root = state.path();
    let mut server = Server::open_with_store(root, StateStore::File).unwrap();
    let (old, old_version) = publish_unified_provider(&mut server, "current", "1", 7);
    let live = server.package_path(&server.state.snapshots[&old]).unwrap();
    drop(server);
    interrupt(
        root,
        "publication-journal",
        json!({
            "tool": "import_package", "args": {"path": path, "expected_current": {"version_hash": old_version, "imports":{}}},
        }),
    );
    let saved = root.join("saved");
    fs::rename(&live, &saved).unwrap();
    let error = Server::open_with_store(root, StateStore::File)
        .err()
        .unwrap();
    assert!(
        error.message.contains("missing its live directory"),
        "{error}"
    );
    assert!(root.join("pending.pb").is_file());
    let pending = Server::load_snapshot(&root.join("pending-package"))
        .unwrap()
        .0;
    assert_eq!(Server::unified_version_hash(&pending).unwrap(), imported);
    fs::rename(saved, live).unwrap();
    let server = Server::open_with_store(root, StateStore::File).unwrap();
    check_generation(&server, &old_version);
}

#[test]
fn concurrent_import_and_commit_compare_the_same_predecessor() {
    let source = private_state_directory();
    let (id, path) = imported_candidate(source.path());
    for store in [StateStore::File, StateStore::Sqlite] {
        let state = private_state_directory();
        let mut server = Server::open_with_store(state.path(), store).unwrap();
        let (old, old_version) = publish_unified_provider(&mut server, "current", "1", 7);
        let commit = stage_entry_change(&mut server, &old);
        let import =
            json!({"path": path, "expected_current": {"version_hash": old_version, "imports":{}}});
        let service = std::sync::Mutex::new(server);
        let start = std::sync::Barrier::new(2);
        let (commit, import) = std::thread::scope(|scope| {
            let writer = scope.spawn(|| {
                start.wait();
                service.lock().unwrap().call("commit_workspace", commit)
            });
            start.wait();
            let imported = service.lock().unwrap().call("import_package", import);
            (writer.join().unwrap(), imported)
        });
        let (winner, loser) = match (commit, import) {
            (Ok(committed), Err(failed)) => {
                assert_ne!(committed["version_hash"], id);
                (committed, failed)
            }
            (Err(failed), Ok(imported)) => {
                assert_eq!(imported["version_hash"], id);
                (imported, failed)
            }
            other => panic!("expected exactly one successful replacement: {other:?}"),
        };
        assert_eq!(loser.code, "Conflict", "{loser}");
        let current = winner["version_hash"].as_str().unwrap();
        assert_ne!(current, old_version);
        check_generation(&service.lock().unwrap(), current);
        drop(service);
        let reopened = Server::open_with_store(state.path(), store).unwrap();
        check_generation(&reopened, current);
    }
}

#[test]
fn named_and_archived_presentations_require_the_exact_predecessor_after_restart() {
    let source_dir = private_state_directory();
    let mut source = Server::open(source_dir.path()).unwrap();
    let (slot, _) = publish_unified_provider(&mut source, "presentation", "1", 7);
    let original = source.state.snapshots[&slot].clone();
    let inputs = original.publication_inputs().unwrap();
    let entry = original.selection.entry_point.as_ref().unwrap();

    // Dropping the text cannot turn a named key into a historical AST key.
    let mut stripped = original.package();
    let row = stripped.tables.get_mut("functions").unwrap().get_mut(entry).unwrap();
    assert!(row.as_object_mut().unwrap().remove("named_text").is_some());
    let invalid = source_dir.path().join("stripped");
    let error = llmlang_spg::save(&invalid, &stripped, SaveOptions::default()).unwrap_err();
    assert!(error.to_string().contains("semantic function identity mismatch"), "{error}");
    assert!(!invalid.exists());

    // Archive the intact predecessor before the live directory is replaced.
    let archive = source_dir.path().join("archived");
    llmlang_spg::save(&archive, &original.package(), SaveOptions::default()).unwrap();
    write_package_metadata(&archive, &original).unwrap();
    let ws = source.call("open_workspace", json!({"package_name": "presentation"})).unwrap();
    let staged = source.call("apply_change_set", json!({
        "workspace_id": ws["workspace_id"], "expected_revision": 0,
        "idempotency_key": "add-unbound-function",
        "operations": [
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "extra", "signature": "() -> I32",
             "canonical_body": "{ return 19i32; }", "provided_contract": {"local": "plain"}}
        ]
    })).unwrap();
    let extra = staged["identities"]["extra"].as_str().unwrap();
    source.call("commit_workspace", json!({
        "workspace_id": ws["workspace_id"], "expected_revision": staged["revision"]
    })).unwrap();
    let updated = &source.state.snapshots[&slot];
    let named = source.package_path(updated).unwrap();
    assert_eq!(updated.publication_inputs().unwrap(), inputs);
    assert_eq!(updated.selection.entry_point, original.selection.entry_point);
    assert_eq!(updated.tables["bindings"], original.tables["bindings"]);
    assert_eq!(updated.tables["imports"], original.tables["imports"]);
    assert_ne!(updated.tables, original.tables);
    let mut functions = updated.tables["functions"].clone();
    assert!(functions.remove(extra).unwrap()["named_text"].is_object());
    assert_eq!(functions, original.tables["functions"]);
    let dump = |path: &Path| fs::read(path.join("functions.dump")).unwrap();
    assert_ne!(dump(&archive), dump(&named));

    for store in [StateStore::File, StateStore::Sqlite] {
        let directory = private_state_directory();
        let mut server = Server::open_with_store(directory.path(), store).unwrap();
        server.call("import_package", json!({"path": archive})).unwrap();
        let ws = server.call("open_workspace", json!({"package_name": "presentation"})).unwrap();
        let scope = json!({"workspace_id": ws["workspace_id"], "expected_revision": 0});
        assert_eq!(server.call("verify_workspace", scope.clone()).unwrap()["report"]["ok"], true);
        let active = server.package_path(&original).unwrap();
        for (prior, next) in [(&archive, &named), (&named, &archive)] {
            let error = server.call("import_package", json!({"path": next})).unwrap_err();
            assert_eq!(error.code, "Conflict");
            assert_eq!(dump(&active), dump(prior));
            drop(server);
            interrupt(directory.path(), "publication-switched", json!({
                "sqlite": store == StateStore::Sqlite, "tool": "import_package",
                "args": {"path": next, "expected_current": inputs},
            }));
            server = Server::open_with_store(directory.path(), store).unwrap();
            assert_eq!(dump(&active), dump(next));
            assert!(!server.storage.has_pending().unwrap());
            let stale = server.call("commit_workspace", scope.clone()).unwrap_err();
            assert_eq!(stale.code, "Conflict");
            assert!(stale.message.contains("superseded"));
        }
    }
}

#[test]
fn switched_unified_journal_cannot_drop_state_or_change_receipts() {
    let source = private_state_directory();
    let (_, path) = imported_candidate(source.path());
    for store in [StateStore::File, StateStore::Sqlite] {
        for tool in ["commit_workspace", "import_package"] {
            let directory = private_state_directory();
            let root = directory.path();
            let mut server = Server::open_with_store(root, store).unwrap();
            let (other, _) = publish_unified_provider(&mut server, "other", "1", 31);
            let (old, version) = publish_unified_provider(&mut server, "current", "1", 7);
            let commit = stage_entry_change(&mut server, &old);
            let key = commit["workspace_id"].as_str().unwrap().to_owned();
            let args = if tool == "import_package" {
                json!({"path": path, "expected_current": {"version_hash": version, "imports": {}}})
            } else {
                let preview = server.call("verify_workspace", commit.clone()).unwrap();
                assert_eq!(preview["report"]["ok"], true);
                commit
            };
            let predecessor = server.state.clone();
            drop(server);
            interrupt(root, "publication-switched", json!({
                "sqlite": store == StateStore::Sqlite, "tool": tool, "args": args,
            }));
            let mut server = Server::open_state(root, store).unwrap();
            let valid = server.storage.pending().unwrap().unwrap();
            let live = root.join("packages/current/@unified/functions.dump");
            let bytes = fs::read(&live).unwrap();
            let other_inputs = predecessor.snapshots[&other].publication_inputs().unwrap();
            for damage in [
                "catalog", "request", "revision", "status", "scope", "run", "scheduling",
                "dependency", "providers", "affected_callers", "lifecycle_contexts", "feature_contexts",
            ] {
                let mut broken = valid.clone();
                let draft = broken.state.workspaces.get_mut(&key).unwrap();
                match damage {
                    "catalog" => { broken.state.snapshots.remove(&other).unwrap(); }
                    "request" => draft.requests.clear(),
                    "revision" => draft.revision += 1,
                    _ if tool == "import_package" => continue,
                    "status" => draft.reports.get_mut(&draft.revision).unwrap()["report"]["ok"] = json!(false),
                    "scope" => draft.reports.get_mut(&draft.revision).unwrap()["revision"] = json!(0),
                    "run" => draft.reports.get_mut(&draft.revision).unwrap()["run_ids"] = json!(["absent"]),
                    "scheduling" => draft.reports.get_mut(&draft.revision).unwrap()["scheduling_projection"] =
                        json!({"context": "stale"}),
                    "dependency" => {
                        let gate = &mut draft.reports.get_mut(&draft.revision).unwrap()["dependency_upgrade"];
                        gate.as_object_mut().unwrap().remove("ok").unwrap();
                    }
                    "feature_contexts" => draft.reports.get_mut(&draft.revision).unwrap()["dependency_upgrade"][damage] =
                        json!(["ab".repeat(32)]),
                    "lifecycle_contexts" => draft.reports.get_mut(&draft.revision).unwrap()["dependency_upgrade"][damage] =
                        json!({"x86_64-linux": "ab".repeat(32)}),
                    "providers" | "affected_callers" => {
                        let report = draft.reports.get_mut(&draft.revision).unwrap();
                        report["dependency_upgrade"][damage]["other"] = if damage == "providers" {
                            other_inputs.clone()
                        } else {
                            json!({"caller": other_inputs, "providers": {}})
                        };
                    }
                    _ => unreachable!(),
                }
                server.storage.save_pending(broken).unwrap();
                drop(server);
                let err = Server::open_with_store(root, store).err().expect(damage);
                assert!(err.message.contains("journal"), "{damage}: {err}");
                if matches!(damage, "providers" | "affected_callers" | "lifecycle_contexts" | "feature_contexts") {
                    assert!(err.message.contains("selection differs from verified revision"), "{damage}: {err}");
                }
                server = Server::open_state(root, store).unwrap();
                assert!(server.state == predecessor);
                assert!(server.storage.has_pending().unwrap());
                assert_eq!(fs::read(&live).unwrap(), bytes);
            }
            server.storage.save_pending(valid.clone()).unwrap();
            drop(server);
            for _ in 0..2 {
                let recovered = Server::open_with_store(root, store).unwrap();
                assert!(recovered.state == valid.state);
                assert!(!recovered.storage.has_pending().unwrap());
            }
        }
    }
}

#[test]
fn unified_draft_reopen_replays_function_text_and_request_inputs() {
    for store in [StateStore::File, StateStore::Sqlite] {
        let directory = private_state_directory();
        let root = directory.path();
        let mut server = Server::open_with_store(root, store).unwrap();
        let (old, _) = publish_unified_provider(&mut server, "current", "1", 7);
        let commit = stage_entry_change(&mut server, &old);
        let key = commit["workspace_id"].as_str().unwrap();
        let saved = server.state.clone();
        for damage in ["text", "hash", "operations", "result"] {
            let mut broken = saved.clone();
            let workspace = broken.workspaces.get_mut(key).unwrap();
            let receipt = workspace.requests.get_mut("replace-entry").unwrap();
            let row = workspace.program.tables.get_mut("functions").unwrap().values_mut().next().unwrap();
            match damage {
                "text" => row["named_text"]["version"] = json!(42),
                "hash" => row["body_hash"] = json!("0".repeat(64)),
                "operations" => receipt.operations = json!([]),
                "result" => receipt.result["workspace_id"] = json!("other"),
                _ => unreachable!(),
            }
            server.storage.save_state(&broken).unwrap();
            drop(server);
            let err = Server::open_with_store(root, store).err().expect(damage);
            assert!(err.message.contains("workspace"), "{err}");
            server = Server::open_state(root, store).unwrap();
            assert!(server.state == broken);
        }
        server.storage.save_state(&saved).unwrap();
        drop(server);
        let mut recovered = Server::open_with_store(root, store).unwrap();
        assert!(recovered.state == saved);
        recovered.call("commit_workspace", commit).unwrap();
    }
}

#[test]
fn switched_unified_import_needs_the_selected_provider_before_replay() {
    let source = private_state_directory();
    let mut author = Server::open(source.path()).unwrap();
    let (_, pin) = publish_unified_provider(&mut author, "leaf", "1", 16);
    let (slot, _) = publish_unified_provider(&mut author, "caller", "1", 3);
    let candidate = crate::tests::republish_with_changed_pin(&mut author, &slot, "leaf", &pin, "select");
    for store in [StateStore::File, StateStore::Sqlite] {
        let directory = private_state_directory();
        let root = directory.path();
        let mut server = Server::open_with_store(root, store).unwrap();
        let (leaf, _) = publish_unified_provider(&mut server, "leaf", "1", 16);
        let prior = server.state.clone();
        drop(server);
        interrupt(root, "publication-switched", json!({
            "sqlite": store == StateStore::Sqlite, "tool": "import_package",
            "args": {"path": candidate["package_path"]},
        }));
        let mut server = Server::open_state(root, store).unwrap();
        let pending = server.storage.pending().unwrap().unwrap();
        // A partial restore omitted the same provider in both state records.
        // The caller dump, manifest, journal slot and all its pins agree.
        let mut partial = prior.clone();
        let mut journal = pending.clone();
        for state in [&mut partial, &mut journal.state] {
            state.snapshots.remove(&leaf).unwrap();
            state.workspaces.clear();
        }
        server.storage.save_state(&partial).unwrap();
        server.storage.save_pending(journal).unwrap();
        drop(server);
        let error = Server::open_with_store(root, store).err().unwrap();
        assert_eq!(error.code, "MissingDependency", "{error}");
        let mut server = Server::open_state(root, store).unwrap();
        assert!(server.state == partial && server.storage.has_pending().unwrap());
        server.storage.save_state(&prior).unwrap();
        server.storage.save_pending(pending.clone()).unwrap();
        drop(server);
        let recovered = Server::open_with_store(root, store).unwrap();
        assert!(recovered.state == pending.state && !recovered.storage.has_pending().unwrap());
    }
}

fn stage_proof(server: &mut Server) -> (String, u64) {
    let ws = server.call("create_package", json!({
        "name": "proof", "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
        "unified": true,
    })).unwrap();
    let id = ws["workspace_id"].as_str().unwrap();
    let revision = server.call("apply_change_set", json!({
        "workspace_id": id, "expected_revision": 0, "idempotency_key": "proof",
        "operations": [
            {"op": "put_contract", "id": "seven",
             "rules": [{"kind":"ensures", "predicate":"result == 7"}]},
            {"op": "put_function", "id": "seven_impl", "signature": "() -> I32",
             "canonical_body": "{ return 7i32; }", "provided_contract": {"local":"seven"}},
            {"op": "put_interface", "signature":"() -> I32", "id":"api",
             "name":"proof.seven", "public_contract":{"local":"seven"}},
            {"op": "bind", "interface":{"local":"api"}, "implementation":{"local":"seven_impl"},
             "expected_implementation": null}
        ],
    })).unwrap()["revision"].as_u64().unwrap();
    (id.to_owned(), revision)
}

#[test]
fn switched_unified_commit_keeps_new_proof_run_receipts() {
    for store in [StateStore::File, StateStore::Sqlite] {
        let directory = private_state_directory();
        let root = directory.path();
        let mut server = Server::open_with_store(root, store).unwrap();
        let (workspace, revision) = stage_proof(&mut server);
        let id = workspace.as_str();
        drop(server);
        interrupt(root, "publication-switched", json!({
            "sqlite": store == StateStore::Sqlite, "tool": "commit_workspace",
            "args": {"workspace_id": id, "expected_revision": revision},
        }));
        let mut server = Server::open_state(root, store).unwrap();
        let valid = server.storage.pending().unwrap().unwrap();
        let mut omitted = valid.clone();
        let draft = omitted.state.workspaces.get_mut(id).unwrap();
        assert!(!draft.program.tables["verification_runs"].is_empty());
        draft.reports.get_mut(&revision).unwrap().as_object_mut().unwrap().remove("run_ids").unwrap();
        server.storage.save_pending(omitted).unwrap();
        drop(server);
        let err = Server::open_with_store(root, store).err().unwrap();
        assert!(err.message.contains("omitted a new verification run"), "{err}");
        let mut server = Server::open_state(root, store).unwrap();
        assert!(server.storage.has_pending().unwrap() && server.state.snapshots.is_empty());
        server.storage.save_pending(valid.clone()).unwrap();
        drop(server);
        let recovered = Server::open_with_store(root, store).unwrap();
        assert!(recovered.state == valid.state && !recovered.storage.has_pending().unwrap());
    }
}

#[test]
fn unified_evidence_identities_survive_only_exact_publication_and_restart() {
    for store in [StateStore::File, StateStore::Sqlite] {
        let directory = private_state_directory();
        let root = directory.path();
        let mut server = Server::open_with_store(root, store).unwrap();
        let (workspace, revision) = stage_proof(&mut server);
        let scope = json!({"workspace_id": workspace, "expected_revision": revision});
        server.call("verify_workspace", scope.clone()).unwrap();
        server.call("commit_workspace", scope).unwrap();
        let before = server.state.clone();
        let (id, program) = before.snapshots.first_key_value().unwrap();
        let path = server.package_path(program).unwrap();
        let inputs = program.publication_inputs().unwrap();
        for (table, field, replacement, reason) in [
            ("verification_obligations", "verification_context_hash", "a".repeat(64), "obligation identity"),
            ("verification_runs", "status", "UNKNOWN".into(), "run identity"),
            ("verification_runs", "toolchain_digest", "b".repeat(64), "run identity"),
            ("verification_runs", "checked_at", "1".into(), "run identity"),
        ] {
            // Rebuild the physical hashes and indexes. Only the server evidence
            // key is stale. VersionHash deliberately excludes this history.
            let mut changed = before.clone();
            let candidate = changed.snapshots.get_mut(id).unwrap();
            let row = candidate.tables.get_mut(table).unwrap().values_mut().next().unwrap();
            assert_ne!(row[field], replacement);
            row[field] = json!(replacement);
            assert_eq!(candidate.publication_inputs().unwrap(), inputs);
            let archive = root.join(field);
            llmlang_spg::save(&archive, &candidate.package(), SaveOptions::default()).unwrap();
            write_package_metadata(&archive, candidate).unwrap();
            let err = server.call("import_package", json!({
                "path": archive, "expected_current": inputs,
            })).unwrap_err();
            assert!(err.message.contains(reason), "{err}");
            let err = server.persist_publication(changed.clone(), id, &path, "commit_workspace").unwrap_err();
            assert!(err.message.contains(reason), "{err}");
            assert!(server.state == before && server.storage.state().unwrap() == before);
            assert!(!server.storage.has_pending().unwrap());
            assert_eq!(Server::load_snapshot(&path).unwrap().0.package(), program.package());

            // A stale workspace is separate from the valid live publication.
            let mut draft = before.clone();
            draft.workspaces.get_mut(&workspace).unwrap().program = changed.snapshots[id].clone();
            server.storage.save_state(&draft).unwrap();
            drop(server);
            let err = Server::open_with_store(root, store).err().unwrap();
            assert!(err.message.contains(reason), "{err}");
            let recovery = Server::open_state(root, store).unwrap();
            assert!(recovery.storage.state().unwrap() == draft);
            recovery.storage.save_state(&before).unwrap();
            drop(recovery);
            server = Server::open_with_store(root, store).unwrap();
            assert!(server.state == before);
        }
    }
}

#[test]
fn unified_draft_reopen_checks_declaration_keys_and_selected_layouts() {
    let target = json!({"abi": "linux-x86_64-sysv", "version": 1});
    for store in [StateStore::File, StateStore::Sqlite] {
        let directory = private_state_directory();
        let root = directory.path();
        let mut server = Server::open_with_store(root, store).unwrap();
        publish_unified_provider(&mut server, "pending_provider", "1", 7);
        let mut author = |name: &str, operations: Value| {
            let ws = server.call("create_package", json!({
                "name": name, "language_version": llmlang_spg::CALLABLE_EFFECTS_LANGUAGE_VERSION,
                "unified": true,
            })).unwrap();
            let id = ws["workspace_id"].as_str().unwrap();
            let staged = server.call("apply_change_set", json!({
                "workspace_id": id, "expected_revision": 0, "idempotency_key": "records",
                "operations": operations,
            })).unwrap();
            (id.to_owned(), staged)
        };
        let (packet, _) = author("packets", json!([
            {"op":"put_structure","id":"address","name":"packets.Header","parents":[],
             "copy_policy":"copyable","fields":[{"name":"tag","type":"U8"},{"name":"sequence","type":"U32"}]},
            {"op":"put_structure_layout","id":"wire","structure":{"local":"address"},
             "target_abi_profile":target,"fields":[{"name":"sequence","options":[{"byte_order":"net"}]}]},
            {"op":"put_structure_type","id":"ty","layout":{"local":"wire"}},
            {"op":"bind_structure_type","name":"packets.Header","target_abi_profile":target,
             "chosen_type":{"local":"ty"},"expected_type":null},
            {"op":"put_contract","id":"plain","rules":[]},
            {"op":"put_function","id":"body","signature":"() -> I32","canonical_body":"{ return 3i32; }",
             "provided_contract":{"local":"plain"},"arch":"x86_64","os":"linux"},
            {"op":"put_interface","name":"packets.value","id":"api","signature":"() -> I32",
             "public_contract":{"local":"plain"}},
            {"op":"bind","interface":{"local":"api"},"implementation":{"local":"body"},
             "arch":"x86_64","os":"linux","expected_implementation":null},
            {"op":"put_export","interface":{"local":"api"},
             "declaration":{"abi":"linux-x86_64-sysv","symbol":"llmlang_c_exact_value"}}
        ]));
        // A library can select a scalar binding and an unresolved import
        // without data declarations, an executable entry or a C export.
        let (scalar, _) = author("scalar", json!([
            {"op":"put_import","library":"pending_provider","type":"native_package"},
            {"op":"put_contract","id":"plain","rules":[]},
            {"op":"put_function","id":"body","signature":"() -> I32","canonical_body":"{ return 6i32; }",
             "provided_contract":{"local":"plain"}},
            {"op":"put_interface","name":"scalar.one","id":"api","signature":"() -> I32",
             "public_contract":{"local":"plain"}},
            {"op":"bind","interface":{"local":"api"},"implementation":{"local":"body"},"expected_implementation":null}
        ]));
        let (limits, _) = author("limits", json!([
            {"op":"put_constant","name":"limits.limit","id":"limit","type":"I32","value":"17"},
            {"op":"put_import","library":"pending_provider","type":"native_package"}
        ]));
        use crate::changes::initializer_fixture;
        let mut declarations = initializer_fixture::declarations();
        declarations.insert(0, json!({"op":"put_structure","id":"state","name":"slots.State",
            "parents":[],"copy_policy":"copyable","fields":[{"name":"n","type":"I8"}]}));
        let (data, staged) = author("slots", json!(declarations));
        let pin = staged["identities"]["state"].as_str().unwrap();
        let contract = staged["identities"]["empty"].as_str().unwrap();
        let init = server.call("apply_change_set", json!({
            "workspace_id": data, "expected_revision": staged["revision"], "idempotency_key": "init",
            "operations": [initializer_fixture::constructor(pin, "n: 1i8", contract)],
        })).unwrap();
        let function = init["identities"]["init"].as_str().unwrap();
        server.call("apply_change_set", json!({
            "workspace_id": data, "expected_revision": init["revision"], "idempotency_key": "slot",
            "operations": [initializer_fixture::slot(pin, function, contract)],
        })).unwrap();
        let saved = server.state.clone();
        drop(server);
        server = Server::open_with_store(root, store).unwrap();
        assert!(server.state == saved);
        for (id, table, field, replacement) in [
            (&scalar, "bindings", "impl_hash", json!("4".repeat(64))),
            (&scalar, "imports", "library", json!("other")),
            (&scalar, "interfaces", "name", json!("scalar.two")),
            (&scalar, "versions", "version_hash", json!("5".repeat(64))),
            (&packet, "structures", "identity_hash", json!("1".repeat(64))),
            (&packet, "structure_layouts", "layout_descriptor", json!({"size": 33})),
            (&packet, "structure_types", "layout_hash", json!("2".repeat(64))),
            (&packet, "structure_bindings", "target_abi_profile", json!({"abi":target["abi"],"version":2})),
            (&packet, "exports", "declaration", json!({"abi":target["abi"],"symbol":"llmlang_c_other"})),
            (&data, "static_variables", "canonical_initializer", json!(initializer_fixture::call(function, &"3".repeat(64)))),
            (&limits, "constants", "name", json!("limits.changed")),
        ] {
            for damage in ["key", "content", "missing", "unknown"] {
                let mut broken = saved.clone();
                let rows = broken.workspaces.get_mut(id).unwrap().program.tables.get_mut(table).unwrap();
                let (mut key, mut row) = rows.pop_first().unwrap();
                match damage {
                    "key" => key.push('0'),
                    "content" => row[field] = replacement.clone(),
                    "unknown" => row["unrecognized"] = json!(1),
                    _ => {}
                }
                if damage != "missing" {
                    rows.insert(key, row);
                }
                server.storage.save_state(&broken).unwrap();
                drop(server);
                let err = Server::open_with_store(root, store).err()
                    .unwrap_or_else(|| panic!("accepted {damage} in {table}"));
                assert!(err.message.contains("workspace"), "{table}/{damage}: {err}");
                server = Server::open_state(root, store).unwrap();
                assert!(server.state == broken && !server.storage.has_pending().unwrap());
            }
        }
        server.storage.save_state(&saved).unwrap();
        drop(server);
        assert!(Server::open_with_store(root, store).unwrap().state == saved);
    }
}

#[test]
fn forced_evidence_recovers_only_the_exact_open_revision() {
    for store in [StateStore::File, StateStore::Sqlite] {
        let directory = private_state_directory();
        let root = directory.path();
        let mut server = Server::open_with_store(root, store).unwrap();
        let (workspace, revision) = stage_proof(&mut server);
        server.call("commit_workspace", json!({"workspace_id":workspace,"expected_revision":revision})).unwrap();
        let active = server.call("open_workspace", json!({"package_name":"proof"})).unwrap();
        let key = active["workspace_id"].as_str().unwrap();
        let before = server.state.clone();
        let (id, program) = before.snapshots.first_key_value().unwrap();
        let subject = program.tables["verification_obligations"].values()
            .find(|row| row["kind"] == "body_conformance").unwrap()["obligation_hash"].clone();
        let args = json!({"workspace_id":key,"expected_revision":0,"force_verify":{"obligation_hashes":[subject]}});
        let call = json!({"sqlite": store == StateStore::Sqlite, "tool":"verify_workspace","args":args});
        drop(server);
        interrupt(root, "publication-journal", call.clone());
        let server = Server::open_with_store(root, store).unwrap();
        assert!(server.state == before);
        drop(server);
        interrupt(root, "publication-switched", call);
        let mut interrupted = Server::open_state(root, store).unwrap();
        let valid = interrupted.storage.pending().unwrap().unwrap();
        for damage in ["run_ids", "dependency_upgrade"] {
            let mut changed = valid.clone();
            let report = changed.state.workspaces.get_mut(key).unwrap().reports.get_mut(&0).unwrap();
            report[damage] = if damage == "run_ids" { json!([]) } else { Value::Null };
            interrupted.storage.save_pending(changed).unwrap();
            drop(interrupted);
            let err = Server::open_with_store(root, store).err().expect(damage);
            if damage == "dependency_upgrade" {
                assert!(err.message.contains("missing successful dependency verification"), "{err}");
            }
            interrupted = Server::open_state(root, store).unwrap();
        }
        interrupted.storage.save_pending(valid).unwrap();
        drop(interrupted);
        let recovered = Server::open_with_store(root, store).unwrap();
        let published = &recovered.state.snapshots[id];
        let open = recovered.workspace(key).unwrap();
        assert!(open.committed.is_none() && !open.superseded && open.program == *published);
        assert_eq!(program.publication_inputs().unwrap(), published.publication_inputs().unwrap());
        assert_eq!(published.tables["verification_runs"].len(), program.tables["verification_runs"].len() + 1);
        assert_eq!(open.reports[&0]["fresh_obligations"], json!([subject]));
        assert_eq!(open.reports[&0]["evidence_update"], "publication");
    }
}
