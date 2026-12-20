//! Inspect a saved U135 fixture in a separate process after measurement.

use llmlang_spg::selected_manifest::{SelectedManifest, SemanticRoot};
use llmlang_spg::{load, LoadOptions, SUPPORTED_LANGUAGE_VERSIONS};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn proof_audit(package: &llmlang_spg::Package, version: &str, entry: &str, size: usize) -> Value {
    let path = std::env::var_os("LLMLANG_LARGE_SPG_AUDIT_MAPPING").expect("retained migration mapping path");
    let bytes = std::fs::read(path).expect("read retained migration mapping");
    let mapping = llmlang_spg::decode_object(&bytes).expect("canonical migration mapping");
    let [publication] = mapping["packages"].as_array().expect("migration publications").as_slice() else {
        panic!("expected one migrated publication");
    };
    assert_eq!(publication["package"], "scale.mig");
    assert_eq!(publication["new_version_hash"], version);
    assert_eq!(publication["entry_point"]["new_impl_hash"], entry);
    let legacy_entry = publication["entry_point"]["old_impl_hash"].as_str().expect("legacy entry identity");
    let legacy_snapshot = publication["old_snapshot_id"].as_str().expect("legacy snapshot identity");
    llmlang_spg::check_hash(legacy_snapshot).unwrap();

    let functions = &package.tables["functions"];
    let rules = &package.tables["contract_rules"];
    assert_eq!(rules.len(), 1, "expected one shared postcondition");
    let rule = rules.values().next().unwrap();
    assert_eq!(rule["kind"], "ensures");
    assert_eq!(rule["predicate"], "result >= -1");
    let provided = rule["contract_hash"].as_str().expect("shared contract");
    let rule_hash = rule["rule_hash"].as_str().expect("shared rule");
    let mut literals = BTreeSet::new();
    let mut old_ids = BTreeSet::new();
    let mut body_checks = BTreeMap::new();
    for mapped in publication["functions"].as_array().expect("migration identity map") {
        let old = mapped["old_impl_hash"].as_str().expect("legacy implementation identity");
        let new = mapped["new_impl_hash"].as_str().expect("migrated implementation identity");
        llmlang_spg::check_hash(old).unwrap();
        llmlang_spg::check_hash(new).unwrap();
        assert!(old_ids.insert(old), "duplicate legacy migration source");
        assert_eq!(new == entry, old == legacy_entry);
        let function = &functions[new];
        assert_eq!(function["provided_contract_hash"], provided);
        assert_eq!(function["body_hash"], mapped["new_body_hash"]);
        let signature = package.function_signature(function).unwrap();
        let signature = llmlang_spg::function_signature_text(&signature.typed).unwrap();
        assert_eq!(signature, if new == entry { "() -> I64" } else { "(a: I64) -> I64" });
        let [returned] = function["canonical_body"]["body"]["statements"]
            .as_array().expect("typed statements").as_slice() else {
            panic!("expected one return statement");
        };
        assert_eq!(returned["kind"], "return");
        let value = returned["value"]["value"].as_i64().expect("seeded I64 literal");
        if new == entry {
            assert_eq!(value, -1);
        }
        assert!(literals.insert(value), "duplicate fixture literal");
        assert!(body_checks.insert(new, json!({
            "legacy_implementation": old, "seeded_value": value, "body_hash": function["body_hash"],
        })).is_none(), "duplicate migrated implementation");
    }
    assert_eq!(literals, (-1..i64::try_from(size).unwrap()).collect());
    assert_eq!(body_checks.keys().copied().collect::<BTreeSet<_>>(), functions.keys().map(String::as_str).collect());

    let obligations = &package.tables["verification_obligations"];
    let runs = &package.tables["verification_runs"];
    let mut run_map = BTreeMap::new();
    for (run_id, run) in runs {
        assert_eq!(run["status"], "VERIFIED");
        assert_eq!(run["run_id"], *run_id);
        llmlang_spg::check_hash(run["toolchain_digest"].as_str().expect("verified toolchain")).unwrap();
        let obligation = run["obligation_hash"].as_str().expect("run's obligation");
        assert!(run_map.insert(obligation, run).is_none(), "multiple runs for one obligation");
    }
    let mut callers = BTreeSet::new();
    for (obligation_id, obligation) in obligations {
        assert_eq!(obligation["kind"], "body_conformance");
        assert_eq!(obligation["obligation_hash"], *obligation_id);
        assert!(obligation.get("public_contract_hash").is_none());
        let caller = obligation["caller_impl_hash"].as_str().expect("audited proof caller");
        assert!(callers.insert(caller), "multiple body obligations for one caller");
        let context = obligation["verification_context_hash"].as_str().expect("verification context");
        llmlang_spg::check_hash(context).unwrap();
        let run = run_map.remove(obligation_id.as_str()).expect("verified run for this obligation");
        let body = body_checks.get_mut(caller).expect("body belongs to the audited mapping");
        body["obligation_hash"] = json!(obligation_id);
        body["verification_context_hash"] = json!(context);
        body["run"] = run.clone();
    }
    assert!(run_map.is_empty(), "unmatched verification run");
    assert_eq!(callers, body_checks.keys().copied().collect());

    json!({
        "workload":"literal-shared-postcondition", "legacy_snapshot": legacy_snapshot,
        "mapping_sha256": format!("{:x}", Sha256::digest(bytes)),
        "provided_contract_hash": provided, "rule_hash": rule_hash, "postcondition":"result >= -1",
        "legacy_entry": legacy_entry, "body_checks": body_checks,
    })
}

#[test]
#[ignore = "run separately on a saved large-SPG experiment package"]
fn audit_saved_package() {
    let path = PathBuf::from(std::env::var_os("LLMLANG_LARGE_SPG_AUDIT_PACKAGE").unwrap());
    let suite = std::env::var("LLMLANG_LARGE_SPG_SUITE").unwrap();
    let size = std::env::var("LLMLANG_LARGE_SPG_N")
        .unwrap()
        .parse::<usize>()
        .unwrap();
    let package = load(&path, &SUPPORTED_LANGUAGE_VERSIONS, LoadOptions::default()).unwrap();
    assert!(package.is_unified_profile());
    let sizes: BTreeMap<_, _> = package
        .tables
        .iter()
        .map(|(name, rows)| (name.as_str(), rows.len()))
        .collect();
    let mut versions = package.tables["versions"].iter();
    let (version, record) = versions.next().expect("one selected publication");
    assert!(versions.next().is_none());
    let manifest: SelectedManifest =
        serde_json::from_value(record["selected_manifest"].clone()).unwrap();
    assert_eq!(&manifest.version_hash().unwrap(), version);
    let mut entries = manifest.roots.iter().filter_map(|root| match root {
        SemanticRoot::EntryPoint { impl_hash } => Some(impl_hash),
        _ => None,
    });
    let entry = entries.next().expect("one entry root");
    assert!(entries.next().is_none());
    assert!(package.tables["functions"].contains_key(entry));
    match suite.as_str() {
        "library" => {
            assert_eq!(sizes["functions"], size);
            assert_eq!(manifest.implementations.len(), size);
            assert_eq!(manifest.contract_requests.len(), size);
        }
        "migration" => {
            assert_eq!(sizes["functions"], size + 1);
            assert_eq!(sizes["imports"], 0);
        }
        _ => panic!("unknown U135 fixture suite {suite}"),
    }
    let mut report = json!({
        "suite": suite,
        "n": size,
        "table_rows": sizes,
        "version_hash": version,
        "entry_impl_hash": entry,
    });
    match std::env::var("LLMLANG_LARGE_SPG_WORKLOAD") {
        Err(std::env::VarError::NotPresent) => {}
        Ok(workload) if workload == "literal-shared-postcondition" => {
            assert_eq!(suite, "migration");
            report["proof_audit"] = proof_audit(&package, version, entry, size);
        }
        _ => panic!("unknown saved package workload"),
    }
    println!("U135 package audit {report}");
}
