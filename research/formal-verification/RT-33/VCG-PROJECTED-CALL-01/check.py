"""Replay the maintained projected call and bind ordered verification rows to exact identities."""

import argparse
from collections import Counter
from hashlib import sha256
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
PIN = "dcdb667327fd19914d3e0f3a929a5a4e5680d604"
TESTS = ROOT / "draft/build/server/tests"
PREFIX = ["left", "base"]


def exact(path):
    """Read a source or receipt whose live bytes agree with the pinned revision."""
    value = path.read_bytes()
    assert value == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return value


def report_rows(response):
    """Extract the ordinary verifier report from a verify reply or denied publication."""
    report = response.get("verification", response)
    while isinstance(report.get("report"), dict):
        report = report["report"]
    return report


def replay(server):
    """Collect relevant RPC evidence while executing the maintained normal-entry scenario."""
    sys.path.insert(0, str(TESTS))
    from mcp_e2e import TestSession, shutdown_suite_daemons
    from state_exclusive_call_target import check_projected_exclusive_call

    original = TestSession.call
    batches, reports, builds = {}, [], []
    labels = iter(("provider", "invalid", "valid", "midpoint-controls", "unsupported-controls"))

    def capture(client, method, arguments, *, succeeds=True):
        result = original(client, method, arguments, succeeds=succeeds)
        if method == "apply_change_set":
            label = next(labels)
            batches[label] = {"operations": arguments["operations"], "identities": result["identities"]}
        if method == "verify_workspace" or (method == "commit_workspace" and not succeeds):
            report = report_rows(result)
            failure_envelope = result.get("verification", result)
            failures = [{k: row[k] for k in ("kind", "evidence") if k in row}
                        for row in failure_envelope["failures"]]
            reports.append({"method": method, "status": report["status"], "failures": failures,
                            "checks": report["state_mutation_checks"]})
        if method == "build_package":
            builds.append({"optimization": "O3" if arguments["optimize"] else "O0",
                           "target": arguments["target"],
                           "exports": sorted(result["exports"])})
        return result

    try:
        with TemporaryDirectory(prefix="llmlang-vcg-projected-call-") as scratch:
            with patch.object(TestSession, "call", capture):
                check_projected_exclusive_call(server, Path(scratch))
    finally:
        shutdown_suite_daemons()
    assert next(labels, None) is None
    return batches, reports, builds


def calls_for(report, implementation, callee, required, projection):
    """Bind caller rows to the exact callee, contract and resolved projection."""
    rows = [row for row in report["checks"] if row["implementation_hash"] == implementation
            and row.get("callee_impl_hash") is not None]
    assert rows and all(row["callee_impl_hash"] == callee and row["required_contract_hash"] == required
                        and row["component_projection"] == projection for row in rows)
    return rows


def contract_rules(batch):
    """Read only the exact scalar self-field predicate grammar of the captured contracts."""
    contract, = [row for row in batch["operations"] if row["op"] == "put_state_contract"]
    role, = contract["state_signature"]["roles"]
    assert role["name"] == "self" and all(field["type"] == "I64" for field in role["shape"]["fields"])
    fields = [tuple(field["path"]) for field in role["shape"]["fields"]]

    def decode(predicate):
        """Keep comparison order, exact field path and state phase."""
        match predicate:
            case {"op": "field", "role": "self", "path": path, "state": phase}:
                assert tuple(path) in fields and phase in {"current", "before", "after"}
                return (phase, *path)
            case {"op": "int", "value": value} if type(value) is int:
                return value
            case {"op": "binary", "operator": operator, "left": left, "right": right}:
                assert operator in {"and", "le", "ge"}
                return (operator, decode(left), decode(right))
            case _:
                raise ValueError(predicate)

    return [(rule["kind"], rule["check_boundary"], decode(rule["predicate"])) for rule in contract["rules"]]


def inspect(batches, reports):
    """Match the published provider body, state boundaries and exact failure controls."""
    provider = batches["provider"]
    callee, required, leaf = (provider["identities"][key] for key in ("advance", "plain", "leaf"))
    plain, = [op for op in provider["operations"] if op["op"] == "put_contract"]
    assert plain["id"] == "plain" and not plain["rules"]
    lower, upper = ("current", "lower"), ("current", "upper")
    assert contract_rules(provider) == [
        ("invariant", "operation_exit", ("and", ("ge", lower, 0), ("le", lower, upper))),
        ("invariant", "write", ("le", upper, 2)),
        ("transition", "operation_exit", ("le", ("before", "upper"), ("after", "upper"))),
    ]
    provider_fn, = [op for op in provider["operations"] if op["op"] == "put_function"]
    writes = re.findall(r"self\.(upper|lower) = ([0-9]+)i64;", provider_fn["canonical_body"])
    assert provider_fn["canonical_body"] == "{ " + " ".join(f"self.{name} = {value}i64;" for name, value in writes) + " }"
    assert writes == [("upper", "2"), ("lower", "1")]
    footprint = [PREFIX + [name] for name, _ in writes]
    invalid, invalid_commit, valid, warm, midpoint, unsupported = reports
    assert [row["status"] for row in reports] == [
        "REJECTED", "REJECTED", "VERIFIED", "VERIFIED", "REJECTED", "UNSUPPORTED"]
    assert invalid["failures"] == invalid_commit["failures"]
    assert valid["checks"] == warm["checks"]

    compared = {}
    for label, report, names in (("invalid", invalid, ("update",)), ("valid", valid, ("update", "aliased", "staged"))):
        batch = batches[label]
        assert contract_rules(batch) == [
            ("invariant", "write", ("le", ("current", *PREFIX, "lower"), int(label == "valid"))),
            ("transition", "operation_exit",
             ("le", ("before", *PREFIX, "lower"), ("after", *PREFIX, "lower"))),
        ]
        projection = [{"name": "left", "struct_impl_hash": batch["identities"]["branch"]},
                      {"name": "base", "struct_impl_hash": leaf}]
        for name in names:
            implementation = batch["identities"][name]
            function, = [op for op in batch["operations"] if op.get("id") == name]
            assert f'call("{callee}", "{required}", ' in function["canonical_body"]
            rows = calls_for(report, implementation, callee, required, projection)
            counts = Counter(row["check_boundary"] for row in rows)
            assert counts["observation"] == 3 and counts["write"] == 4
            for row in rows:
                assert row["step"] == (2 if name == "staged" else 1)
                match row["check_boundary"]:
                    case "write":
                        assert row["writes"] == [footprint[row["callee_step"] - 1]]
                    case "observation":
                        assert not row["writes"]
                    case "operation_exit":
                        assert row["writes"] == footprint
                    case _:
                        raise AssertionError(row)
            bad = [row for row in rows if row["status"] != "VERIFIED"]
            if label == "invalid":
                changed, = bad
                assert changed["check_boundary"] == "write" and changed["callee_step"] == 2
            else:
                assert not bad
            compared[f"{label}/{name}"] = dict(counts)

    failure, = invalid["failures"]
    before, after = (failure["evidence"][label] for label in ("before", "after"))
    assert (before["left.base.lower"], before["left.base.upper"]) == (0, 2)
    assert (after["left.base.lower"], after["left.base.upper"]) == (1, 2)
    controls = {row["evidence"]["implementation_hash"]: row for row in midpoint["failures"]}
    control_ids = batches["midpoint-controls"]["identities"]
    assert controls.keys() == {control_ids["midpoint"], control_ids["caller_exit"]}
    observation = controls[control_ids["midpoint"]]
    assert observation["kind"] == "state-invariant-on-observation"
    assert observation["evidence"]["before"] == observation["evidence"]["after"] == {
        "left.base.lower": 1, "left.base.upper": 0}
    transition = controls[control_ids["caller_exit"]]["evidence"]
    assert "callee_impl_hash" not in transition
    assert (transition["before"]["left.base.upper"], transition["after"]["left.base.upper"]) == (2, 1)
    admitted_call, = [row for row in midpoint["checks"] if row["implementation_hash"] == control_ids["caller_exit"]
                      and row.get("callee_impl_hash") == callee and row["rule_kind"] == "transition"]
    assert admitted_call["status"] == "VERIFIED"
    unsupported_ids = batches["unsupported-controls"]["identities"]
    assert {row["evidence"]["implementation_hash"] for row in unsupported["failures"]} == {
        unsupported_ids[name] for name in ("staged_alias", "repeated", "repeated_alias", "guarded")}
    return {"callee": callee, "required": required, "footprint": footprint,
            "bound_rows_by_caller": compared, "outside_projected_frame": ["reserve"]}


def main():
    """Record source and tool identities, Lean reports and runtime boundary data."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    sources = [TESTS / name for name in ("state_exclusive_call_target.py", "state_mutation_target.py",
                                         "associated_operations_target.py", "mcp_e2e.py")]
    source_hashes = {str(path.relative_to(ROOT)): sha256(exact(path)).hexdigest() for path in sources}
    prior = HERE.parent / "NATIVE-VCG-ROUTE-INVENTORY-01/evidence.json"
    baseline = json.loads(exact(prior))
    tool_paths = vars(args) | {name: Path(environ[name]).resolve(strict=True) for name in ("BOOGIE", "Z3")}
    tool_hashes = {name: sha256(path.read_bytes()).hexdigest() for name, path in tool_paths.items()}
    assert all(tool_hashes[key] == baseline["tools"][key] for key in ("server", "BOOGIE", "Z3"))
    lean_file = HERE / "Projection.lean"
    lean_result = subprocess.run([args.lean, str(lean_file)], text=True, capture_output=True, check=True, timeout=60)
    lines = lean_result.stdout.splitlines()
    assert len(lines) == 12 and all(line.startswith("'ProjectedCall.") for line in lines)
    assert "sorryAx" not in lean_result.stdout and not lean_result.stderr
    batches, reports, builds = replay(args.server)
    findings = inspect(batches, reports)
    assert [(row["target"], row["optimization"]) for row in builds] == [("linux-x86_64", "O0"), ("linux-x86_64", "O3")]
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "test_sources": source_hashes,
                      "tools": tool_hashes, "lean_version": subprocess.check_output([args.lean, "--version"], text=True).strip(),
                      "lean_source": sha256(lean_file.read_bytes()).hexdigest(), "lean_axioms": lines,
                      "prior_route_receipt": sha256(exact(prior)).hexdigest(),
                      "operation_batches": batches, "runtime_reports": reports, "native_builds": builds,
                      "binding_comparison": findings}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
