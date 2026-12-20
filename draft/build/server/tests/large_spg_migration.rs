//! Large-SPG migration scale measurements (plan item 135).
//!
//! The migration surface of plan item 135 — "migrating a large historical
//! state" — is measured end to end through the production migration entry
//! point [`llmlang_server::Server::migrate_unified_copy`]: a legacy-profile
//! package with N functions is authored through the public workspace API,
//! published with its binding version, and migrated to a content-addressed
//! unified publication. The fixture is deterministic: every function body and
//! every contract derives from the index and the seed by exact formatting,
//! no random source participates.
//!
//! Assertions check correctness at scale, never time: the migration must
//! publish exactly one converted package, the converted package must be a
//! unified-profile package carrying all N functions, and its VersionHash
//! must re-derive from the stored tables. The timing values are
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
//! The U135 observer optionally requests monotonic stage markers and the saved
//! package through `LLMLANG_LARGE_SPG_MARKERS` and `LLMLANG_LARGE_SPG_AUDIT_PACKAGE`.

#[path = "../../library/tests/support/large_spg_markers.rs"]
mod large_spg_markers;

use large_spg_markers::StageMeasurements;
use llmlang_server::{Server, StateStore};
use llmlang_spg::{
    load, selected_manifest::SelectedManifest, LoadOptions, CALLABLE_EFFECTS_LANGUAGE_VERSION,
    SUPPORTED_LANGUAGE_VERSIONS,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;

/// The legacy fixture package name (the migrator keys its outputs by it).
const PACKAGE_NAME: &str = "scale.mig";
const SHARED_POSTCONDITION: &str = "result >= -1";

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
    stages: &mut StageMeasurements,
    proof_bearing: bool,
) -> (String, Option<Value>) {
    let workspace = stages.timed("authoring_create", || {
        server
            .call("create_package", json!({
                "name": PACKAGE_NAME, "language_version": CALLABLE_EFFECTS_LANGUAGE_VERSION,
            }))
            .unwrap()
    });
    let id = workspace["workspace_id"].as_str().unwrap().to_owned();
    let rules = if proof_bearing {
        json!([{"kind": "ensures", "predicate": SHARED_POSTCONDITION}])
    } else {
        json!([])
    };
    let mut operations = vec![
        json!({"op": "set_version", "version": "1", "expected_version": null}),
        json!({"op": "put_contract", "id": "plain", "rules": rules}),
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
    let submitted = stages.timed("authoring_apply", || {
        server
            .call("apply_change_set", json!({
                "workspace_id": id, "expected_revision": 0,
                "idempotency_key": format!("scale-{PACKAGE_NAME}"),
                "operations": operations,
            }))
            .unwrap()
    });
    let verified = stages.timed("verification", || {
        server
            .call("verify_workspace", json!({
                "workspace_id": id, "expected_revision": 1,
            }))
            .unwrap()
    });
    let proof = proof_bearing.then(|| {
        assert_eq!(verified["report"]["ok"], true);
        let report = &verified["report"]["report"];
        assert_eq!(report["status"], "VERIFIED");
        let checks = report["checks"].as_array().expect("ordinary scalar proof checks");
        let identities = report["identities"].as_object().expect("resolved check identities");
        let submitted_ids = submitted["identities"].as_object().expect("submitted fixture identities");
        let provided = submitted_ids["plain"].as_str().expect("shared contract identity");
        let expected: BTreeSet<_> = submitted_ids.iter().filter(|(name, _)| *name != "plain")
            .map(|(_, id)| id.as_str().expect("submitted implementation identity")).collect();
        assert_eq!(expected.len(), n + 1);
        assert_eq!(checks.len(), expected.len());
        assert_eq!(identities.len(), expected.len());
        let mut exact = BTreeMap::new();
        for check in checks {
            let alias = check["function"].as_str().expect("check alias");
            let identity = &identities[alias];
            let implementation = identity["implementation_hash"].as_str().expect("checked implementation");
            assert!(expected.contains(implementation));
            assert_eq!(identity["provided_contract_hash"], provided);
            assert_eq!(identity["required_or_public_contract_hash"], provided);
            assert_eq!(check["body"], "verified");
            assert_eq!(check["refinement"], "verified");
            for role in ["provided", "public"] {
                assert_eq!(check["domains"][role]["status"], "inhabited");
            }
            let exact_check = json!({
                "alias": alias,
                "identity": identity,
                "body_procedure": check["body_procedure"].as_str().expect("body procedure"),
                "refinement_procedure": check["refinement_procedure"].as_str().expect("refinement procedure"),
                "body": check["body"],
                "refinement": check["refinement"],
                "domains": check["domains"],
            });
            assert!(exact.insert(implementation, exact_check).is_none(), "duplicate implementation check");
        }
        assert_eq!(exact.keys().copied().collect::<BTreeSet<_>>(), expected);
        let source = report["boogie_source_sha256"].as_str().expect("actual Boogie source");
        llmlang_spg::check_hash(source).unwrap();
        for role in ["Boogie", "Z3"] {
            let tool = &report["tools"][role];
            assert!(tool["version"].is_string());
            llmlang_spg::check_hash(tool["executable_sha256"].as_str().expect("actual proof executable")).unwrap();
        }
        json!({
            "postcondition": SHARED_POSTCONDITION,
            "status": "VERIFIED",
            "boogie_source_sha256": source,
            "tools": report["tools"],
            "provided_contract_hash": provided,
            "entry_implementation": submitted_ids["main"],
            "submitted_identities": submitted_ids,
            "checks": exact,
        })
    });
    drop(verified);
    drop(submitted);
    let report_ok = stages.observed("authoring_commit", || {
        server
            .call("commit_workspace", json!({
                "workspace_id": id, "expected_revision": 1,
            }))
            .unwrap()
    });
    let snapshot = report_ok["snapshot_id"].as_str().expect("the legacy publication commits").to_owned();
    (snapshot, proof)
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
    let proof_bearing = match std::env::var("LLMLANG_LARGE_SPG_WORKLOAD") {
        Err(std::env::VarError::NotPresent) => false,
        Ok(value) if value == "literal-shared-postcondition" => true,
        _ => panic!("unknown migration workload"),
    };
    assert!(!proof_bearing || seed == 0, "matched postcondition workload requires the registered seed");
    let mut stages = StageMeasurements::from_env(7);

    // The state directory must be owner-private (the server refuses a
    // group- or world-accessible directory), so the fixture builds its own
    // 0700 temp directory instead of relying on the environment default.
    let directory = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mut server = stages.timed("server_open", || {
        Server::open_with_store(directory.path(), StateStore::Json).unwrap()
    });
    let (old, proof) = author_legacy_package(&mut server, n, seed, &mut stages, proof_bearing);
    drop(server);

    // The production offline migration over the sealed historical state.
    let migrated = stages.timed("migration", || {
        Server::migrate_unified_copy(directory.path(), None, None).unwrap()
    });
    assert_eq!(migrated["converted"], json!([PACKAGE_NAME]));
    let inputs = &migrated["publications"][&old];
    assert_eq!(inputs["package"], PACKAGE_NAME);
    assert_eq!(inputs["imports"], json!({}));

    // Correctness at scale: the converted package exists under its
    // live package directory, is a unified-profile publication, and
    // carries every migrated function with its identity re-deriving from the
    // stored tables.
    let destination = directory.path().join("packages").join(PACKAGE_NAME).join("@unified");
    let converted = stages.timed("migrated_load", || {
        load(&destination, &SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap()
    });
    assert!(converted.is_unified_profile(), "the migrated package is unified");
    assert_eq!(converted.tables["functions"].len(), n + 1, "every function migrates");
    assert!(converted.tables["imports"].is_empty());
    let version = inputs["version_hash"].as_str().unwrap();
    let manifest: SelectedManifest = serde_json::from_value(
        converted.tables["versions"][version]["selected_manifest"].clone(),
    ).unwrap();
    assert_eq!(manifest.version_hash().unwrap(), version);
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

    let mut result = json!({
        "schema": 1,
        "suite": "migration",
        "n": n,
        "seed": seed,
        "revision": revision,
        "peak_rss_kib_process": peak_rss_kib(),
        "converted_version_hash": version,
    });
    if let Some(mut proof) = proof {
        proof["legacy_snapshot"] = json!(old);
        result["legacy_snapshot"] = json!(old);
        if let Some(path) = std::env::var_os("LLMLANG_LARGE_SPG_AUDIT_MAPPING") {
            let bytes = std::fs::read(directory.path().join("migration-mapping.pb")).expect("migration identity map");
            let mut file = OpenOptions::new().write(true).create_new(true).open(path).expect("fresh audit mapping path");
            file.write_all(&bytes).expect("retain the exact migration identity map");
        }
        let rules = &converted.tables["contract_rules"];
        let rule = rules.values().next().expect("migrated shared rule");
        assert_eq!(rules.len(), 1);
        assert_eq!(rule["kind"], "ensures");
        assert_eq!(rule["predicate"], SHARED_POSTCONDITION);
        let obligations = &converted.tables["verification_obligations"];
        let runs = &converted.tables["verification_runs"];
        assert_eq!(obligations.len(), n + 1);
        assert_eq!(runs.len(), n + 1);
        assert!(obligations.values().all(|row| row["kind"] == "body_conformance"));
        let callers: std::collections::BTreeSet<_> = obligations.values()
            .map(|row| row["caller_impl_hash"].as_str().expect("migrated proof caller"))
            .collect();
        assert_eq!(callers, converted.tables["functions"].keys().map(String::as_str).collect());
        let proved: std::collections::BTreeSet<_> = runs.values().map(|run| {
            assert_eq!(run["status"], "VERIFIED");
            run["obligation_hash"].as_str().expect("verified migrated obligation")
        }).collect();
        assert_eq!(proved, obligations.keys().map(String::as_str).collect());
        result["workload"] = json!("literal-shared-postcondition");
        result["functional_proof"] = proof;
    }
    journal(&stages.finish(result, &destination));
}
