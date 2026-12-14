//! Large-SPG migration scale measurements (plan item 135).
//!
//! The migration surface of plan item 135 — "migrating a large historical
//! state" — is measured end to end through the production migration entry
//! point [`llmlang_server::Server::migrate_unified_copy`]: a legacy-profile
//! package with N functions is authored through the public workspace API,
//! published with its binding version, and migrated to a content-addressed
//! unified snapshot. The fixture is deterministic: every function body and
//! every contract derives from the index and the seed by exact formatting,
//! no random source participates.
//!
//! Assertions check correctness at scale, never time: the migration must
//! publish exactly one converted snapshot, the converted package must be a
//! unified-profile package carrying all N functions, and its snapshot
//! identity must re-derive from the stored tables. The timing values are
//! journal-only diagnostics appended as one JSON Lines record to the file
//! named by `LLMLANG_LARGE_SPG_RESULTS`; the Python harness
//! `draft/build/server/tests/large_spg_scale.py` collects them into the
//! machine-readable research data.
//!
//! The verification stage of authoring runs the real Boogie/Z3 toolchain
//! (`DOTNET_ROOT` and `BOOGIE` environment variables, Z3 through `Z3` or
//! `PATH`), so the whole suite is `#[ignore]`d and driven by the harness,
//! which also sets the verification environment. The stage list keeps
//! verification wall time separate from the migration wall time.

use llmlang_server::{Server, StateStore};
use llmlang_spg::{
    load, unified_snapshot_id, LoadOptions, CALLABLE_EFFECTS_LANGUAGE_VERSION,
    SUPPORTED_LANGUAGE_VERSIONS,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::time::Instant;

/// The legacy fixture package name (the migrator keys its outputs by it).
const PACKAGE_NAME: &str = "scale.mig";

fn peak_rss_kib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status.lines().find(|line| line.starts_with("VmHWM:")).and_then(|line| {
                line.split_whitespace().nth(1).and_then(|value| value.parse().ok())
            })
        })
        .expect("Linux /proc/self/status carries VmHWM")
}

fn timed<T>(stages: &mut BTreeMap<String, u128>, name: &str, run: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = run();
    stages.insert(name.to_string(), start.elapsed().as_nanos());
    result
}

fn journal(record: &serde_json::Value) {
    let Some(path) = std::env::var_os("LLMLANG_LARGE_SPG_RESULTS") else {
        return;
    };
    let line = format!("{record}\n");
    let mut file = OpenOptions::new().create(true).append(true).open(&path).expect("results file");
    file.write_all(line.as_bytes()).expect("append results record");
}

/// Author the legacy fixture package with `n` functions through the public
/// workspace API: a binding version, one contract, `n` distinct scalar
/// bodies over one shared signature, and the entry-point selection the
/// publication gate requires. Returns the measured stage map so the
/// authoring cost stays separable from the migration cost.
fn author_legacy_package(
    server: &mut Server,
    n: usize,
    seed: u64,
    stages: &mut BTreeMap<String, u128>,
) {
    let workspace = timed(stages, "authoring_create", || {
        server
            .call("create_package", json!({
                "name": PACKAGE_NAME, "language_version": CALLABLE_EFFECTS_LANGUAGE_VERSION,
            }))
            .unwrap()
    });
    let id = workspace["workspace_id"].as_str().unwrap().to_owned();
    let mut operations = vec![
        json!({"op": "set_version", "version": "1", "expected_version": null}),
        json!({"op": "put_contract", "id": "plain", "rules": []}),
    ];
    // One distinct admitted scalar body per function: every body returns its
    // own integer literal, so every implementation carries its own identity
    // while all of them share the signature shape. The executable entry
    // point must be parameterless, so the fixture adds one parameterless
    // "main" over its own distinct literal beside the n parameterized
    // functions.
    operations.push(json!({
        "op": "put_function", "id": "main",
        "signature": "() -> I64",
        "canonical_body": format!("{{ return {}; }}", (seed as i64) - 1),
        "provided_contract": {"local": "plain"},
    }));
    for index in 0..n {
        operations.push(json!({
            "op": "put_function", "id": format!("f{index}"),
            "signature": "(a: I64) -> I64",
            "canonical_body": format!("{{ return {}; }}", (seed as i64) + index as i64),
            "provided_contract": {"local": "plain"},
        }));
    }
    operations.push(json!({
        "op": "set_entry_point", "implementation": {"local": "main"}, "expected_implementation": null,
    }));
    timed(stages, "authoring_apply", || {
        server
            .call("apply_change_set", json!({
                "workspace_id": id, "expected_revision": 0,
                "idempotency_key": format!("scale-{PACKAGE_NAME}"),
                "operations": operations,
            }))
            .unwrap()
    });
    timed(stages, "verification", || {
        server
            .call("verify_workspace", json!({
                "workspace_id": id, "expected_revision": 1,
            }))
            .unwrap()
    });
    let report_ok = server
        .call("commit_workspace", json!({
            "workspace_id": id, "expected_revision": 1,
        }))
        .unwrap();
    assert_eq!(report_ok["snapshot_id"].is_string(), true, "the legacy publication commits");
}

#[test]
#[ignore = "scale measurement: drive through draft/build/server/tests/large_spg_scale.py with the Boogie environment"]
fn large_spg_migration_scale() {
    let n = std::env::var("LLMLANG_LARGE_SPG_N")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(25);
    let seed = std::env::var("LLMLANG_LARGE_SPG_SEED")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let revision = std::env::var("LLMLANG_LARGE_SPG_REVISION").unwrap_or_else(|_| "unknown".into());
    let mut stages = BTreeMap::new();

    // The state directory must be owner-private (the server refuses a
    // group- or world-accessible directory), so the fixture builds its own
    // 0700 temp directory instead of relying on the environment default.
    let directory = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mut server = timed(&mut stages, "server_open", || {
        Server::open_with_store(directory.path(), StateStore::Json).unwrap()
    });
    author_legacy_package(&mut server, n, seed, &mut stages);
    drop(server);

    // The production offline migration over the sealed historical state.
    let migrated = timed(&mut stages, "migration", || {
        Server::migrate_unified_copy(directory.path(), None, None).unwrap()
    });
    // The response reports exactly one converted snapshot beside the reused
    // destinations; its key list is keyed by the historical snapshot ids.
    let converted_ids = migrated["converted"].as_array().expect("the migration reports converted snapshots");
    assert_eq!(converted_ids.len(), 1, "the run converts exactly the fixture package");
    let new_snapshot = converted_ids[0].as_str().expect("a converted snapshot id").to_owned();

    // Correctness at scale: the converted package exists under its
    // content-derived destination, is a unified-profile publication, and
    // carries every migrated function with its identity re-deriving from the
    // stored tables.
    let destination = directory.path().join("packages").join(PACKAGE_NAME).join(&new_snapshot);
    let converted = timed(&mut stages, "migrated_load", || {
        load(&destination, &SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap()
    });
    assert!(converted.is_unified_profile(), "the migrated package is a unified snapshot");
    assert_eq!(converted.tables["functions"].len(), n + 1, "every function migrates");
    assert_eq!(
        unified_snapshot_id(PACKAGE_NAME, &converted.manifest, &converted.tables).unwrap(),
        new_snapshot,
        "the converted snapshot identity re-derives from the stored tables",
    );
    // The conversion preserves the exact function bodies: the migrated row
    // set still returns the same seeded literals (the parameterless entry
    // over its own literal below the parameterized range).
    let bodies = converted.tables["functions"].values().map(|row| {
        row["canonical_body"]["body"]["statements"][0]["value"]["value"]
            .as_i64()
            .expect("every migrated body keeps its literal return")
    });
    let mut expected: Vec<i64> = (0..n).map(|index| (seed as i64) + index as i64).collect();
    expected.push((seed as i64) - 1);
    let mut actual: Vec<i64> = bodies.collect();
    actual.sort_unstable();
    expected.sort_unstable();
    assert_eq!(actual, expected, "the migrated bodies keep their seeded literals");

    journal(&json!({
        "schema": 1,
        "suite": "migration",
        "n": n,
        "seed": seed,
        "revision": revision,
        "stages_ns": stages,
        "peak_rss_kib_process": peak_rss_kib(),
        "converted_snapshot_id": new_snapshot,
    }));
}
