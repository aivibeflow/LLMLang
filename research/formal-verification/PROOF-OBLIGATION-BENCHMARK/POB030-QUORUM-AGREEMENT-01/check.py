"""Replay exact quorum predicates, proof roles and ordinary finite native behavior."""

import argparse
import ctypes
from hashlib import sha256
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
HELPERS = BENCH + "/POB014-OPTION-ROUTING-01/check.py"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
TESTS = "draft/build/server/tests"
VARS = ("a1", "a2", "a3", "b1", "b2", "b3")
VARIANTS = ("majority", "pairwise", "threshold_one")
SIGNATURE = "(" + ", ".join(variable + ": I64" for variable in VARS) + ") -> I64"
O1 = ("((result == 0 or result == 2) or a1 + a2 + a3 >= 2)",
      "((result == 0 or result == 1) or b1 + b2 + b3 >= 2)")
O2 = ("result <= 2",)
ROUTES = (
    ("majority_full", "majority", True, O1 + O2, True),
    ("pairwise_full", "pairwise", True, O1 + O2, True),
    ("threshold_full", "threshold_one", True, O1 + O2, False),
    ("threshold_o1", "threshold_one", True, O1, False),
    ("threshold_o2", "threshold_one", True, O2, False),
    ("majority_wide", "majority", False, O1 + O2, False),
)


def author(client, scope, bodies, admission=False, ensures=()):
    """Create ordinary explicit supplied and public contracts for the selected body."""
    from mcp_e2e import apply_request, local

    workspace = client.call("create_package", {"name": "pob030_" + scope, "language_version": "2.5.8.1.1"})
    requires = [f"0 <= {var} <= 1" for var in VARS] if ensures else []
    if admission:
        requires.extend(f"a{i} + b{i} <= 1" for i in range(1, 4))
    clauses = [("requires", rule) for rule in requires] + [("ensures", rule) for rule in ensures]
    if ensures:
        clauses.insert(len(requires), ("ensures", "0 <= result <= 3"))
    ops = [{"op": "set_version", "version": "1", "expected_version": None},
           {"op": "put_contract", "id": "option_contract",
            "rules": [{"kind": kind, "predicate": rule} for kind, rule in clauses]}]
    for name, body in bodies.items():
        api = name + "_api"
        ops.extend([
            {"op": "put_function", "id": name, "signature": SIGNATURE, "canonical_body": body,
             "provided_contract": local("option_contract")},
            {"op": "put_interface", "id": api, "name": name, "public_contract": local("option_contract")},
            {"op": "bind", "interface": local(api), "implementation": local(name), "expected_implementation": None},
            {"op": "put_export", "interface": local(api),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob030_" + name}},
        ])
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "quorum", ops))


def votes(mask):
    """Recover the three distinct voters named by the benchmark mask."""
    return frozenset(index for index in range(3) if mask & (1 << index))


def fn_result(left, right, variant):
    """Predict separated commits using independent set cardinality."""
    threshold = 1 if variant == "threshold_one" else 2
    return int(len(left) >= threshold) + 2 * int(len(right) >= threshold)


def failed_obligations(left, right, result):
    """Check majority-of-distinct-voters and agreement separately."""
    commits_a, commits_b = bool(result & 1), bool(result & 2)
    return {
        "O1": (commits_a and len(left) < 2) or (commits_b and len(right) < 2),
        "O2": commits_a and commits_b,
    }


def record_native(client, bodies, helper):
    """Build and exercise all original inputs through the ordinary C ABI."""
    from mcp_e2e import scope

    workspace = author(client, "finite_observations", bodies)
    assert helper.report(client, workspace)["status"] == "NO_OBLIGATIONS"
    snapshot = client.call("commit_workspace", scope(workspace))
    selections = helper.resolve(client, {"snapshot_id": snapshot["snapshot_id"]}, workspace, VARIANTS, bodies)
    runs = {}
    for mode, optimize in (("O0", False), ("O3", True)):
        built = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                                               "artifact_kind": "c_shared", "optimize": optimize})
        assert built["verification_status"] == "unchecked"
        path = Path(built["artifact"])
        observed_path = path.rename(path.with_name("quorum-" + mode + "-" + path.name))
        try:
            native = ctypes.CDLL(str(observed_path))
            rows = {}
            for variant in VARIANTS:
                implementation = getattr(native, "llmlang_c_pob030_" + variant)
                implementation.argtypes = (ctypes.c_int64,) * 6
                implementation.restype = ctypes.c_int64
                samples = []
                for a, b in product(range(8), repeat=2):
                    left, right = votes(a), votes(b)
                    flags = [int(index in members) for members in (left, right) for index in range(3)]
                    result = implementation(*flags)
                    assert result == fn_result(left, right, variant)
                    admitted = left.isdisjoint(right)
                    samples.append({"masks": [a, b], "admitted": admitted, "commit": result,
                                    "failures": failed_obligations(left, right, result) if admitted else None})
                cohort = [row for row in samples if row["admitted"]]
                outside = [row for row in samples if not row["admitted"]]
                assert len(cohort) == 27 and len(outside) == 37
                expected = (18, 12) if variant == "threshold_one" else (0, 0)
                assert tuple(sum(row["failures"][key] for row in cohort) for key in ("O1", "O2")) == expected
                if variant != "threshold_one":
                    assert sum(row["commit"] == 3 for row in outside) == 16
                rows[variant] = samples
            runs[mode] = {"artifact_sha256": helper.digest(observed_path), "observations": rows}
        finally:
            observed_path.unlink()
    return {"selected": selections, "runs": runs}


def record_proofs(client, bodies, helper, scratch, emitted):
    """Record each ordinary proof role, its query and actual publication outcome."""
    from mcp_e2e import scope

    results = {}
    for label, name, admission, ensures, valid in ROUTES:
        workspace = author(client, label, {name: bodies[name]}, admission, ensures)
        identity = helper.resolve(client, {"workspace_id": workspace["workspace_id"]}, workspace, (name,), bodies)
        report = helper.report(client, workspace)
        publish = client.call("commit_workspace", scope(workspace), succeeds=report["ok"])
        assert report["status"] == ("VERIFIED" if valid else "REJECTED"), (label, report)
        decision = "published" if valid else publish["code"]
        assert decision == ("published" if valid else "VerificationFailed")
        assert {row["obligation"]["kind"] for row in report["attempts"]} == {"body_conformance", "public_refinement"}, report
        check, = report["checks"]
        assert check["body"] == ("verified" if valid else "error") and check["refinement"] == "verified"
        if not valid:
            witness, = check["body_counterexamples"]
            assert witness["status"] == "confirmed-source" and witness["observed_outcome"]["error"] is None
            arguments = witness["arguments"]
            assert all(arguments[key] in (0, 1) for key in VARS)
            a, b = (frozenset(index for index in range(3) if arguments[key + str(index + 1)])
                    for key in ("a", "b"))
            actual = witness["observed_outcome"]["value"]
            assert actual == fn_result(a, b, name) and a.isdisjoint(b) == admission
            failures = failed_obligations(a, b, actual)
            assert (O1[0] in ensures and failures["O1"]) or (O2[0] in ensures and failures["O2"])
        wire = report["wire_sha256"]
        query = scratch / (wire + ".bpl")
        assert helper.digest(query) == wire
        text = query.read_text()
        for index in range(3):
            assert (f"((arg_{index} + arg_{index + 3}) <= 1)" in text) == admission
        assert ("(result_value <= 2)" in text) == (O2[0] in ensures)
        assert ("(((arg_0 + arg_1) + arg_2) >= 2)" in text) == (O1[0] in ensures)
        (emitted / (label + ".bpl")).write_text(text)
        results[label] = {"identity": identity[name], "admission": admission,
                          "required": ensures, "published": decision, "report": report}
    return results


def main():
    """Run the pinned ordinary server and archive exact backed dispositions."""
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("checkout", "server", "queries"):
        parser.add_argument(argument, type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    source_pins = {}
    for relative in (PROTOCOL["fixture"], HELPERS, CAPTURE, f"{TESTS}/mcp_e2e.py",
                     f"{TESTS}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"):
        exact = subprocess.check_output(["git", "-C", root, "show", f"{PROTOCOL['baseline']}:{relative}"])
        assert exact == (root / relative).read_bytes()
        source_pins[relative] = sha256(exact).hexdigest()
    spec = importlib.util.spec_from_file_location("quorum_route_helpers", root / HELPERS)
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    assert helper.digest(args.server) == helper.SERVER_HASH
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", helper.SERVER_SOURCE,
                                        PROTOCOL["baseline"], "--", "draft/src/server", "draft/src/library",
                                        "draft/build/server/Cargo.lock"])
    sys.path.insert(0, str(root / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons

    args.queries.mkdir(exist_ok=True)
    body_path = HERE / "bodies.json"
    bodies = {name: item["canonicalBody"] for name, item in json.loads(body_path.read_text()).items()}
    try:
        with TemporaryDirectory(prefix="llmlang-quorum-") as temp:
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": temp, "TMPDIR": temp}):
                with server(args.server.resolve(), Path(temp) / "catalog") as client:
                    proof = record_proofs(client, bodies, helper, Path(temp), args.queries)
                    native = record_native(client, bodies, helper)
    finally:
        shutdown_suite_daemons()
    print(json.dumps({"baseline": PROTOCOL["baseline"], "source_pins": source_pins, "python": platform.python_version(),
                      "server": helper.SERVER_HASH, "runner": helper.digest(Path(__file__)), "bodies": helper.digest(body_path),
                      "verifiers": {name: helper.digest(Path(os.environ[name])) for name in ("BOOGIE", "Z3")},
                      "proof_routes": proof, "native": native}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
