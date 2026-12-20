"""Independently review current required workflow selections and retain the coverage gaps."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import subprocess
from unittest.mock import patch

from live import BASE, CASES, RT33

HERE = Path(__file__).resolve().parent
LEGACY = "6cde2554e638bd9cd9027eb991c2488b218580ee"
ROOT_CI = ".github/workflows/ci-required.yml"
PUBLIC = RT33 / "VCG-CLEAN-CI-ACCEPTANCE-01/public.json"
MATRIX = RT33 / "VCG-MANAGED-CI-COVERAGE-01/evidence.json"
CANDIDATE = {
    "authoring": {
        "exact_subroutes": ["VCG-MIGRATION-GATE-01/evidence.json"],
        "detached": ["VCG-MANDATORY-SCALAR-CALL-01/evidence.json", "VCG-SCALAR-COLD-IMPORT-01/evidence.json"],
        "remaining": "The maintained first scalar fixture had a concrete Boogie-unavailable refusal. The imported proof history and detached proof do not authorize this ordinary commit or the remainder of scalar, modular and certificate workloads.",
    },
    "numeric": {
        "exact_subroutes": ["NATIVE-VCG-ROUTE-INVENTORY-01/evidence.json"],
        "related_or_bounded": ["VCG-COMPOSITION-PHASE-01/direct-proof.json", "VCG-COMPOSITION-PHASE-01/timings-37.json",
                               "VCG-STATE-CERTIFICATE-DEADLINE-01/evidence.json"],
        "remaining": "Full proof and native build coverage for narrowing, conversion, floats and wide square-root cases, build refusal and overflow behavior require exact independent subject/oracle matching.",
    },
    "abi": {
        "exact_subroutes": ["VCG-MANAGED-CI-COVERAGE-01/evidence.json", "NATIVE-VCG-ROUTE-INVENTORY-01/evidence.json"],
        "remaining": "Dependent-record movement and selected state or region receipts do not discharge the scalar layout obligation. The actual clean size fixture refused. Complete C ABI, callback, ownership, platform and cleanup rows remain.",
    },
    "io": {
        "exact_subroutes": ["VCG-MANDATORY-INDEPENDENT-IO-01/evidence.json",
                            "VCG-INDEPENDENT-IO-DISCOVERY-01/evidence.json",
                            "VCG-MANDATORY-MOVABLE-ERRNO-01/evidence.json"],
        "remaining": "The exact independent libc leaf uses explicit syscall assumptions. The exact movable errno subroute needs the checked libc dependency under limited discovery. Remaining libc and shared errno source/build/refusal cases need matched evidence.",
    },
    "scheduling": {
        "related_or_bounded": ["VCG-CLEAN-CI-ACCEPTANCE-01/local.json"],
        "remaining": "The required native-concurrency atomics and hosted-thread job is separate. Its partial local observation does not qualify any of the nine scheduling suite callsites as a complete supported workload.",
    },
    "linux_rust": {
        "related_or_bounded": ["VCG-CLEAN-CI-ACCEPTANCE-01/local.json"],
        "remaining": "No complete clean locked build and run of both maintained Cargo target collections was observed.",
    },
    "linux_packages": {
        "exact_subroutes": ["VCG-CLEAN-CI-ACCEPTANCE-01/local.json", "NATIVE-VCG-ROUTE-INVENTORY-01/evidence.json"],
        "remaining": "The 358-entry catalogue and one byte-prefix workstream retain their scopes. The complete package path, including source wrappers, managed and ownership cases, requires clean normal native proof and execution with permitted assumptions.",
    },
    "linux_migrations": {
        "related_or_bounded": ["EXACT-LAYOUT-DUAL-ABI-01/evidence.json", "FP8-CLASSIFICATION-CORRESPONDENCE-01/evidence.json"],
        "remaining": "No exact clean proof and runtime manifest matches the selected v8/v9 tool builds, v11 daemon/offline upgrade and old f64/f80 alias compilation. Platform similarities cannot replace historical subject pins.",
    },
}


def module(path, key):
    """Select a prior exact audit implementation for its pure inventory helpers."""
    spec = importlib.util.spec_from_file_location(key, path)
    loaded = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(loaded)
    return loaded


def blob(checkout, path, revision=BASE):
    """Read a source or archived evidence blob at its exact Git revision."""
    return subprocess.check_output(["git", "-C", checkout, "show", f"{revision}:{path}"])


def recorded_input(checkout, path):
    """Bind every current executable inventory input to the named source."""
    data = blob(checkout, path)
    assert data == (checkout / path).read_bytes(), path
    return data


def selectors(checkout):
    """Reconstruct current managed workload and exact aggregate status replays."""
    previous = module(checkout / RT33 / "VCG-MANAGED-CI-COVERAGE-01/check.py", "old_ci_inventory")
    current = module(checkout / RT33 / "VCG-MIGRATION-GATE-01/check.py", "old_gate_audit")
    archived = json.loads(blob(checkout, MATRIX))["inventory"]
    with patch.multiple(previous, exact=lambda path: recorded_input(checkout, path), MAIN=BASE, ROOT=checkout):
        runtime = previous.inventory()
    assert archived["branches"] == json.loads(json.dumps(runtime["branches"]))
    assert archived["hosted_runs"] == runtime["hosted_runs"]
    public = json.loads(blob(checkout, PUBLIC))
    assert set(public["required_status_checks"]) == {"ci-required", "ci-policy", "external-pr-approval-policy"}
    with patch.multiple(current, pinned=lambda path: recorded_input(checkout, path), ROOT=checkout):
        graph = current.workflow_closure()
        inventory = current.inventory(graph)
        outcomes = current.aggregate_replays(graph, inventory, os.environ["PATH"])
    assert len(runtime["branches"]) == inventory["managed_provisioning_instances"] == 8
    legacy_recipe_differences = [path for path in graph if blob(checkout, path, LEGACY) != blob(checkout, path)]
    assert legacy_recipe_differences == [ROOT_CI]
    scope_steps = graph[ROOT_CI][1]["jobs"]["scope"]["steps"]
    assert any("check_research_registry.py" in step.get("run", "") for step in scope_steps)
    assert graph[ROOT_CI][1]["jobs"]["ci-required"]["steps"][0]["run"] == current.yaml.load(
        blob(checkout, ROOT_CI, LEGACY), Loader=current.yaml.BaseLoader)["jobs"]["ci-required"]["steps"][0]["run"]
    return runtime, inventory, outcomes, public


def classify(checkout, branches, live):
    """Reconcile existing candidate evidence without promoting anything beyond exact scope."""
    rows = {}
    for group, item in branches.items():
        declared = CANDIDATE[group]
        candidate = {}
        for kind in ("exact_subroutes", "detached", "related_or_bounded"):
            candidate[kind] = {path: sha256(blob(checkout, RT33 / path)).hexdigest() for path in declared.get(kind, [])}
        checks = item.get("python_selection", {})
        maintained = {name: shape for name, shape in live["cases"].items() if shape["group"] == group}
        exact = {}
        for name, row in maintained.items():
            scenario, = [entry for entry in checks["scenarios"] if entry["callee"] == name]
            assert scenario["module_sha256"] == live["fixture_sources"][scenario["module"]]
            exact[name] = {"selected_oracle": scenario, "result": row["disposition"],
                           "proof_dispositions": Counter(probe["evidence"]["status"] for probe in row["rpc"]
                                                         if "status" in probe["evidence"]),
                           "ordinary_successful_commits": sum(probe.get("publication") is not None for probe in row["rpc"]),
                           "ordinary_refused_commits": sum(probe.get("error") is not None and probe["method"] == "commit_workspace"
                                                           for probe in row["rpc"]),
                           "solver_counts": row["actual_direct_z3_checks_by_operation"],
                           "successful_exec_roles": row["successful_exec_roles"]}
        rows[group] = {"hosted_name": item["hosted_name"], "whole_candidate_qualified": False,
                       "recipes": item["selected_workflow_commands"], "candidate": candidate, "new_live": exact,
                       "defined_scenario_sites": len(checks.get("scenarios", [])),
                       "defined_literal_mcp_sites": len(checks.get("literal_mcp_calls", [])),
                       "remaining": declared["remaining"]}
        for key in ("cargo_targets", "checkout_refs", "fetched_archive_refs", "maintained_entry_sources"):
            if key in item:
                rows[group][key] = item[key]
    return rows



def comparison_row(row):
    """Normalize identities only where the paired benchmark chose distinct structure names."""
    observed = {key: value for key, value in row.items() if key != "struct_impl_hash"}
    for key in ("rules", "conflicts"):
        if key in row:
            observed[key] = [{field: content for field, content in rule.items() if field != "struct_impl_hash"}
                             for rule in row[key]]
    return observed


def compare_composition(checkout, live):
    """Check shared contract/rule identities, source oracle and matched differing subjects."""
    ledger = blob(checkout, RT33 / "VCG-COMPOSITION-PHASE-01/timings-37.json")
    previous = json.loads(ledger)["cases"]
    statics = live["cases"]["check_state_composition"]["rpc"]
    observed = [row["evidence"].get("state_composition_checks", [])
                for row in statics if row["method"] == "verify_workspace"]
    assert len(observed) == len(previous) * 2 == 10
    report = []
    for index, case in enumerate(previous):
        relation, comparison, mode = case["fixture"]
        witnesses = [v for v in (-2**63, -1, 0, 1, 2**63 - 1)
                     if v >= 0 and (v >= 0 if comparison == "ge" else v < 0)]
        expected = ("VERIFIED" if witnesses else "REJECTED") if mode == "static" else None
        newer = observed[2 * index:2 * index + 2]
        assert newer[0] == newer[1]
        legacy = case["legacy"]
        if mode == "static":
            expected_boogie = "0 verified, 1 error" if witnesses else "1 verified, 0 errors"
            assert all(trial["exit"] == 0 and expected_boogie in trial["stdout"] for trial in legacy["trials"])
            matched = []
            for actual, older in zip(newer, case["native"], strict=True):
                current_row, = actual
                previous_row, = older["rows"]
                assert current_row["status"] == expected
                assert comparison_row(current_row) == comparison_row(previous_row)
                assert current_row["struct_impl_hash"] != previous_row["struct_impl_hash"]
                assert all(current["struct_impl_hash"] != old["struct_impl_hash"]
                           for current, old in zip(current_row["rules"], previous_row["rules"], strict=True))
                matched.append(current_row["struct_impl_hash"])
        else:
            assert newer == [[], []] and legacy is None
            matched = []
        report.append({"maintained_variant": [relation, comparison, mode], "expected_joint_status": expected,
                       "current_outer_implementation_hash": matched[0] if matched else None,
                       "archived_benchmark_outer_implementation_hash": case["identities"]["outer"],
                       "checked_full_sign_quotient": [-2**63, -1, 0, 1, 2**63 - 1]})
    return {"prior_ledger_sha256": sha256(ledger).hexdigest(), "same_contract_and_rule_identity": True,
            "same_structure_subject": False, "cases": report}


def ledger_bytes(path):
    """Read raw JSON or the unchanged compressed archive."""
    raw = path.read_bytes()
    return gzip.decompress(raw) if path.suffix == ".gz" else raw


def matched_prefix(live, managed_bytes):
    """Compare exact source, conditional rows and observed admission across tool discovery."""
    group = "check_stdlib_read_prefix"
    archive = json.loads(managed_bytes)
    assert archive["baseline"] == live["baseline"] and archive["fixture_sources"] == live["fixture_sources"]
    restricted = live["cases"][group]
    managed = archive["cases"][group]
    assert restricted["disposition"] == "fixture assertion" and managed["disposition"] == "passed"
    assert "boogie" not in restricted["successful_exec_roles"] and managed["successful_exec_roles"]["boogie"] == 4
    assert set(managed["observed_managed_libraries"]) == {"libhostfxr.so", "libhostpolicy.so", "libcoreclr.so"}
    restricted_first = next(row["evidence"] for row in restricted["rpc"] if row["method"] == "verify_workspace")
    managed_first = next(row["evidence"] for row in managed["rpc"] if row["method"] == "verify_workspace")
    assert restricted_first["status"] == "ERROR" and "Boogie was not found" in restricted_first["diagnostic"]
    assert managed_first["status"] == "PARTIALLY_VERIFIED"
    assert restricted_first["boogie_source_sha256"] == managed_first["boogie_source_sha256"]
    assert restricted_first["syscall_checks"] == managed_first["syscall_checks"]
    assert len(restricted_first["syscall_checks"]) == 6
    assert all(row["status"] == "PROVED_UNDER_ASSUMPTION" and row["predicate"] == "read_writes_prefix(dst)"
               for row in restricted_first["syscall_checks"])
    assert not any(row["method"] == "commit_workspace" for row in restricted["rpc"])
    commits = [row for row in managed["rpc"] if row["method"] == "commit_workspace"]
    assert len(commits) == 3 and [row["error"] for row in commits] == [None, None, "VerificationFailed"]
    witness = {"dst_len": 2, "bytes_read": 1, "index": 1, "value_before": 0, "value_after": 90}
    assert all(row["kind"] == "read-writes-outside-prefix" for row in commits[-1]["evidence"]["failures"])
    assert any(row["evidence"].get("counterexample") == witness for row in commits[-1]["evidence"]["failures"])
    return {"restricted_first_status": restricted_first["status"], "managed_first_status": managed_first["status"],
            "same_boogie_source_sha256": restricted_first["boogie_source_sha256"],
            "same_conditional_syscall_rows": 6, "managed_successful_commits": 2,
            "managed_refused_commits": 1, "checked_suffix_write_counterexample": witness,
            "managed_raw_sha256": sha256(managed_bytes).hexdigest()}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--live", type=Path, default=HERE / "live-37.json.gz")
    parser.add_argument("--managed-prefix", type=Path, default=HERE / "managed-prefix.json.gz")
    args = parser.parse_args()
    checkout = args.checkout.resolve()
    current, graph, outcomes, public = selectors(checkout)
    ledger = ledger_bytes(args.live)
    live = json.loads(ledger)
    assert live["baseline"] == BASE and set(live["cases"]) == CASES.keys()
    rows = classify(checkout, current["branches"], live)
    assert rows.keys() == CANDIDATE.keys()
    aggregate = {key: {"total": len(cases), "accepted": sum(row["exit"] == 0 for row in cases.values())}
                 for key, cases in outcomes.items()}
    print(json.dumps({"current": BASE, "archived_hosted_source": LEGACY, "live_sha256": sha256(ledger).hexdigest(),
                      "legacy_ledger_sha256": sha256(blob(checkout, PUBLIC)).hexdigest(),
                      "required_graph": graph, "current_predicate_replay": aggregate, "rows": rows,
                      "composition_cross_comparison": compare_composition(checkout, live),
                      "authoring_prefix_matched_route": matched_prefix(live, ledger_bytes(args.managed_prefix)),
                      "historical_hosted_runs": current["hosted_runs"], "public_required_contexts": public["required_status_checks"],
                      "qualified_whole_managed_groups": sum(row["whole_candidate_qualified"] for row in rows.values())},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
