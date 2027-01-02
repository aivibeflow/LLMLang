"""Inventory pinned verifier routes and freeze production state and native replay observations."""

import argparse
from collections import Counter
from hashlib import sha256
from importlib import import_module
import json
from os import environ
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "313ef05789dc3d98fbfc567f73fe8e853586118f"
SERVER_SOURCE = ROOT / "draft/src/server"
TEST_ROOT = ROOT / "draft/build/server/tests"
SCALAR = HERE.parent / "NATIVE-VCG-BASELINE-01/evidence.json"
VERDICTS = HERE.parents[1] / "RT-36/TOOLCHAIN-VERDICTS-01/evidence.json"
sys.path.insert(0, str(TEST_ROOT))
from mcp_e2e import TestSession, server, shutdown_suite_daemons

CASES = (
    ("constructor", "state_composition_target", "check_composed_constructor", "service"),
    ("mutation", "state_mutation_target", "check_state_mutations", "service"),
    ("exclusive-call", "state_exclusive_call_target", "check_projected_exclusive_call", "service"),
    ("observation", "state_observation_target", "check_staged_projected_observation", "service"),
    ("managed-publication", "exact_managed_transfer_target", "check_exact_account_invariant", "service"),
    ("pointer-provenance", "errno_provenance_target", "check_errno_provenance", "client-root"),
    ("sequence", "byte_prefix_target", "check_byte_prefix", "client"),
)
ROUTES = {
    "scalar_backend.rs": ("boogie_verify::verify", "state_construction_checks", "record_result_checks",
                          "state_mutation_checks", "managed_region_checks", "state_composition_checks",
                          "state_compatibility_checks", "concurrency_checks::run", "floating_checks"),
    "verification_report.rs": ("body_conformance", "public_refinement", "callee_precondition", "call_refinement",
                               "floating_checks", "pointer_origin_checks"),
    "lib.rs": ("fn prepare_backend(", "fn check_plan(", "prove_own_cleanup_provider", "prove_imported_cleanup_call",
               "primitive_contracts::Boundaries", "syscall_contracts::Boundaries", "primitive_boundaries",
               "sequence_checks"),
}


def exact(path):
    """Read data that matches the exact declared source revision."""
    value = path.read_bytes()
    assert value == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return value


def inventory():
    """Locate the pinned entry points and report namespaces used by existing routes."""
    results = {}
    for name, patterns in ROUTES.items():
        path = SERVER_SOURCE / name
        source = exact(path)
        indexed = source.decode().splitlines()
        fields = {pattern: [n for n, line in enumerate(indexed, 1) if pattern in line] for pattern in patterns}
        assert all(fields.values()), (name, fields)
        results[str(path.relative_to(ROOT))] = {"sha256": sha256(source).hexdigest(), "line_index": fields}
    return results


def observe(response):
    """Normalize stable proof dispositions without retaining package history or temporal fields."""
    envelope = response.get("verification", response.get("report", {}))
    if not isinstance(envelope, dict):
        return {}
    report = envelope
    while isinstance(report.get("report"), dict):
        report = report["report"]
    dispositions = {}
    for section, rows in report.items():
        if not isinstance(rows, list) or not (section.endswith("_checks") or section in (
                "checks", "primitive_boundaries", "unsupported", "platform_premises")):
            continue
        counters = Counter()
        for row in rows:
            if not isinstance(row, dict):
                continue
            fields = [str(row[key]) for key in ("kind", "check_boundary", "status", "body", "refinement")
                      if key in row and isinstance(row[key], str)]
            counters["/".join(fields) or "unclassified-row"] += 1
        if rows:
            dispositions[section] = counters
    rows = response.get("failures", envelope.get("failures", []))
    failures = Counter(row.get("kind", "unknown") for row in rows if isinstance(row, dict))
    witnesses = []
    for row in rows:
        evidence = row.get("evidence", {})
        if isinstance(evidence, dict) and any(key in evidence for key in ("arguments", "before", "after")):
            witnesses.append({"kind": row.get("kind"), **{
                key: evidence[key] for key in ("implementation_hash", "callee_impl_hash", "required_contract_hash",
                                               "phase", "component_path", "arguments", "before", "after")
                if key in evidence
            }})
    return {"status": report.get("status"), "proof_sections": dispositions, "failure_kinds": failures,
            "witnesses": witnesses}


def replay(executable, name, module, function, route):
    """Run a maintained scenario, retaining the normal RPC publication and verifier boundaries."""
    runner_file = TEST_ROOT / f"{module}.py"
    runner_source = exact(runner_file)
    execute = getattr(import_module(module), function)
    calls, edited_sources = [], set()
    original = TestSession.call

    def capture(client, method, arguments, *, succeeds=True):
        result = original(client, method, arguments, succeeds=succeeds)
        if method in {"verify_workspace", "commit_workspace", "build_package"}:
            found = {"method": method, "rpc_success": succeeds, "error_code": result.get("code"),
                     **observe(result)}
            if method == "build_package" and succeeds:
                found["target"] = arguments.get("target")
                found["optimize"] = arguments.get("optimize", False)
            calls.append(found)
        if method == "apply_change_set" and succeeds:
            # Scope identifiers and request keys may vary; retain exact records for the operations only.
            change = arguments.get("change_set")
            operations = change.get("operations") if isinstance(change, dict) else arguments.get("operations")
            if operations is not None:
                encoded = json.dumps(operations, sort_keys=True, separators=(",", ":"))
                edited_sources.add(sha256(encoded.encode()).hexdigest())
        return result

    try:
        with TemporaryDirectory(prefix=f"llmlang-vcg-route-{name}-") as scratch, patch.object(TestSession, "call", capture):
            root = Path(scratch)
            if route == "service":
                execute(executable, root)
            else:
                with server(executable, root / "server") as session:
                    if route == "client-root":
                        execute(session, root)
                    else:
                        execute(session)
    finally:
        shutdown_suite_daemons()
    assert calls, name
    return {"source": str(runner_file.relative_to(ROOT)), "test_source_sha256": sha256(runner_source).hexdigest(),
            "maintained_oracle": function, "rpc_observations": calls, "distinct_operation_batch_hashes": sorted(edited_sources)}


def main():
    """Record exact source, tools, frozen prior cohorts and complete maintained test observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    prior = {str(path.relative_to(ROOT)): sha256(exact(path)).hexdigest()
             for path in (SCALAR, VERDICTS, TEST_ROOT / "mcp_e2e.py")}
    routes = inventory()
    observed = {name: replay(args.server, name, module, function, route)
                for name, module, function, route in CASES}
    groups = Counter()
    for case in observed.values():
        for row in case["rpc_observations"]:
            groups[row["method"]] += 1
    tools = {"server": args.server, **{name: Path(environ[name]).resolve(strict=True) for name in ("BOOGIE", "Z3")}}
    print(json.dumps({
        "revision": PIN, "python": platform.python_version(), "route_inventory": routes,
        "prior_inputs": prior, "tools": {key: sha256(value.read_bytes()).hexdigest() for key, value in tools.items()},
        "cases": observed, "rpc_counts": groups,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
