"""Check the ordinary verifier route for the pinned algebraic reduction case."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PIN = PROTOCOL["baseline"]
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
CASES = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/cases"
SUITE = "draft/build/server/tests"
SIGNATURE = "(a: I64, b: I64, c: I64) -> I64"


def sha(data):
    """Identify bytes exactly for replay."""
    return sha256(data).hexdigest()


def author(client, label, bodies, variants):
    """Author scoped additions and exact public calls using the normal API."""
    from mcp_e2e import apply_request, local

    working = client.call("create_package", {"name": label, "language_version": "2.5.8.1.1"})
    rules = [{"kind": "requires", "predicate": f"-2 <= {n} <= 2"} for n in "abc"]
    rules.append({"kind": "ensures", "predicate": "result == (a + b) + c"})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "bounded_sum", "rules": rules},
    ]
    for variant in variants:
        operations.extend([
            {"op": "put_function", "id": variant, "signature": SIGNATURE,
             "canonical_body": bodies[variant], "provided_contract": local("bounded_sum")},
            {"op": "put_interface", "id": variant + "_api", "name": variant,
             "public_contract": local("bounded_sum")},
            {"op": "bind", "interface": local(variant + "_api"), "implementation": local(variant),
             "expected_implementation": None},
            {"op": "put_export", "interface": local(variant + "_api"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob010_" + variant}},
        ])
    return client.call("apply_change_set", apply_request(working["workspace_id"], 0, "author", operations))


def inspect(client, address, ids, bodies, variants):
    """Match exact stored body, public binding and rule inventory."""
    spg = client.call("inspect_spg", address)
    tables = spg["tables"]
    contract = ids["bounded_sum"]
    rules = [row for row in tables["contract_rules"].values() if row["contractHash"] == contract]
    assert sorted(row["kind"] for row in rules) == ["ensures", "requires", "requires", "requires"]
    assert {row["predicate"]["expression"] for row in rules} == {
        "-2 <= a <= 2", "-2 <= b <= 2", "-2 <= c <= 2", "result == (a + b) + c"}
    subjects = {}
    for variant in variants:
        impl, api = ids[variant], ids[variant + "_api"]
        function = tables["functions"][impl]
        assert function["canonicalBody"] == bodies[variant]
        assert function["providedContractHash"] == contract
        assert tables["interfaces"][api]["publicContractHash"] == contract
        selected, = [row for row in tables["bindings"].values() if row["interfaceHash"] == api]
        assert selected["implHash"] == impl
        subjects[variant] = {"implementation": impl, "interface": api,
                             "body_sha256": sha(function["canonicalBody"].encode()),
                             "binding": selected}
    return {"rules": sorted((row["kind"], row["predicate"]["expression"]) for row in rules),
            "contract": contract, "subjects": subjects}


def wire_projection(wire, row, variant):
    """Read exact emitted bounds, operations and refinement assertions for one subject."""
    text = wire.decode()
    procedures = {}
    required = {f"((-2) <= arg_{i}) && (arg_{i} <= 2)" for i in range(3)}
    outcome = "(result_error == 0 && ((result_value == ((arg_0 + arg_1) + arg_2))))"
    for key in ("body_procedure", "refinement_procedure"):
        header, body = text.split("procedure " + row[key] + "(", 1)[1].split("\n{\n", 1)
        body = body.split("\n}", 1)[0]
        assert all(bound in header for bound in required)
        if key == "body_procedure":
            assert outcome in header and "ensures" in header
            assignments = re.findall(r"  (tmp_[01]) := \((arg_[0-2]|tmp_0) ([+-]) (arg_[0-2]|tmp_0)\);", body)
            operators = {
                "left": [("tmp_0", "arg_0", "+", "arg_1"), ("tmp_1", "tmp_0", "+", "arg_2")],
                "right": [("tmp_0", "arg_1", "+", "arg_2"), ("tmp_1", "arg_0", "+", "tmp_0")],
                "mutant": [("tmp_0", "arg_1", "-", "arg_2"), ("tmp_1", "arg_0", "+", "tmp_0")],
            }
            assert assignments == operators[variant] and "result_value := tmp_1;" in body
            assert body.count("result_error := 1; return;") == 2
            procedures[key] = {"assignments": assignments, "signed_bounds": 2}
        else:
            assert body.count(outcome) == 2 and body.count("assert {:msg") == 2
            assert all(bound in body for bound in required)
            procedures[key] = {"same_provider_public_domain": True, "same_outcome": True}
    return procedures


def check_route(client, workspace, variants, captured, root):
    """Read ordinary decisions and locate each actual proof procedure."""
    from mcp_e2e import scope

    verification = client.call("verify_workspace", scope(workspace))
    report = verification["report"]["report"]
    known = {workspace["identities"][item]: item for item in variants}
    rows = {}
    for row in report["checks"]:
        subject = known[report["identities"][row["function"]]["implementation_hash"]]
        rows[subject] = {name: row[name] for name in ("body", "refinement", "body_procedure",
                                                     "refinement_procedure", "body_counterexamples")
                         if name in row}
    assert rows.keys() == set(variants)
    digest = report["boogie_source_sha256"]
    wire = (root / (digest + ".bpl")).read_bytes()
    assert sha(wire) == digest
    for variant, row in rows.items():
        row["decoded_wire"] = wire_projection(wire, row, variant)
    (captured / ("_".join(variants) + ".bpl")).write_bytes(wire)
    return {"report": report["status"], "checks": rows, "boogie_sha256": digest}


def observe(client, snapshot, cohort, optimize):
    """Invoke both ordinary C exports for each independent arithmetic row."""
    output = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                         "artifact_kind": "c_shared", "optimize": optimize})
    artifact = Path(output["artifact"])
    loaded = ctypes.CDLL(str(artifact))
    result = {"elf_sha256": sha(artifact.read_bytes()), "elf_bytes": artifact.stat().st_size,
              "artifact_status": output["verification_status"], "observations": {}}
    for variant in ("left", "right"):
        entry = getattr(loaded, "llmlang_c_pob010_" + variant)
        entry.argtypes = [ctypes.c_int64] * 3
        entry.restype = ctypes.c_int64
        observed = [[*args, entry(*args)] for args, _ in cohort]
        assert observed == [[*args, expected] for args, expected in cohort]
        result["observations"][variant] = observed
    artifact.unlink()
    return result


def replay(client, scratch, captures, bodies):
    """Compare positive ordinary publication and the changed-body refusal."""
    from mcp_e2e import scope

    cohort = [(args, sum(args)) for args in product(range(-2, 3), repeat=3)]
    disagreements = [[*args, value, args[0] + args[1] - args[2]]
                     for args, value in cohort if args[0] + args[1] - args[2] != value]
    assert len(cohort) == 125 and len(disagreements) == 100
    good = author(client, "pob010_association", bodies, ("left", "right"))
    route = check_route(client, good, ("left", "right"), captures, scratch)
    assert route["report"] == "VERIFIED"
    assert all(row["body"] == row["refinement"] == "verified" for row in route["checks"].values())
    snapshot = client.call("commit_workspace", scope(good))
    graph = inspect(client, {"snapshot_id": snapshot["snapshot_id"]},
                    good["identities"], bodies, ("left", "right"))
    native = {label: observe(client, snapshot["snapshot_id"], cohort, optimize)
              for label, optimize in (("O0", False), ("O3", True))}
    bad = author(client, "pob010_subtraction", bodies, ("mutant",))
    bad_graph = inspect(client, {"workspace_id": bad["workspace_id"]},
                        bad["identities"], bodies, ("mutant",))
    negative = check_route(client, bad, ("mutant",), captures, scratch)
    assert negative["report"] == "REJECTED"
    rows = negative["checks"]["mutant"]["body_counterexamples"]
    witnesses = [row for row in rows if row["status"] == "confirmed-source"]
    assert witnesses
    for witness in witnesses:
        a, b, c = (witness["arguments"][n] for n in "abc")
        assert [a, b, c, a + b + c, a + b - c] in disagreements
        assert witness["observed_outcome"] == {"error": None, "value": a + b - c}
    decision = client.call("commit_workspace", scope(bad), succeeds=False)
    assert decision["code"] == "VerificationFailed"
    return {"reference": {"graph": graph, "route": route, "native": native},
            "mutant": {"graph": bad_graph, "route": negative, "publication": decision["code"],
                       "oracle_disagreements": disagreements}}


def main():
    """Pin the Toolchain, run two packages, and preserve exact tool and input identities."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", "server", "captures"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    paths = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    assert sha(args.server.read_bytes()) == SERVER
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only",
                                        SERVER_SOURCE, PIN, "--", *paths])
    sources = {}
    for path in (f"{CASES}/POB-010.json", CAPTURE, f"{SUITE}/mcp_e2e.py",
                 f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"):
        original = subprocess.check_output(["git", "-C", root, "show", PIN + ":" + path])
        assert original == (root / path).read_bytes()
        sources[path] = sha(original)
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons
    args.captures.mkdir()
    original_boogie = Path(os.environ["BOOGIE"])
    tool_hashes = {name: sha(path.read_bytes()) for name, path in (
        ("boogie", original_boogie), ("z3", Path(os.environ["Z3"])), ("server", args.server))}
    body_file = HERE / "bodies.json"
    bodies = {alias: row["canonicalBody"] for alias, row in json.loads(body_file.read_text()).items()}
    try:
        with TemporaryDirectory(prefix="llmlang-pob010-") as directory:
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": str(original_boogie),
                                         "LLMLANG_BPL_CAPTURE": directory, "TMPDIR": directory}):
                with server(args.server, Path(directory) / "catalog") as client:
                    observed = replay(client, Path(directory), args.captures, bodies)
    finally:
        shutdown_suite_daemons()
    print(json.dumps({"baseline": PIN, "server_source": SERVER_SOURCE, "sources": sources,
                      "protocol": sha((HERE / "protocol.json").read_bytes()), "body_file": sha(body_file.read_bytes()),
                      "checker": sha(Path(__file__).read_bytes()), "tool_hashes": tool_hashes,
                      "python": platform.python_version(), **observed}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
