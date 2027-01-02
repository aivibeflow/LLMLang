"""Observe exact half-grid nearest-even rounding and ordinary evidence."""

import argparse
import ctypes
from hashlib import sha256
from fractions import Fraction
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
BASELINE = PROTOCOL["baseline"]
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
CASE = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/cases/POB-018.json"
SUITE = "draft/build/server/tests"
SIGNATURE = "(n: I64) -> I64"


def digest(path):
    """Identify the exact file bytes used in the replay."""
    return sha256(path.read_bytes()).hexdigest()


def author(client, variant, body):
    """Use the same exact provided and public contracts for both bodies."""
    from mcp_e2e import apply_request, local

    workspace = client.call("create_package", {"name": "pob018_" + variant, "language_version": "2.5.8.1.1"})
    doubled = "(result + result)"
    even = " or ".join(f"result == {value}" for value in (-4, -2, 0, 2, 4))
    nearest = f"n - 1 <= {doubled} and {doubled} <= n + 1"
    rules = [
        {"kind": "requires", "predicate": "-7 <= n <= 7"},
        {"kind": "ensures", "predicate": f"({nearest}) and ({doubled} == n or ({even}))"},
    ]
    ops = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "rounding_contract", "rules": rules},
        {"op": "put_function", "id": "sum", "signature": SIGNATURE, "canonical_body": body,
         "provided_contract": local("rounding_contract")},
        {"op": "put_interface", "id": "api", "name": "nearest_even", "public_contract": local("rounding_contract")},
        {"op": "bind", "interface": local("api"), "implementation": local("sum"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob018_round"}},
    ]
    result = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "author", ops))
    return result, rules


def case_observations(client, workspace, variant, body, rules, expected, changed, scratch, captures):
    """Check exact authored graph, verification route, and ordinary acceptance consequences."""
    from mcp_e2e import scope

    ok = variant == "reference"
    r = client.call("verify_workspace", scope(workspace))
    proof = r["report"]["report"]
    assert r["report"]["ok"] is ok and proof["status"] == ("VERIFIED" if ok else "REJECTED")
    check, = proof["checks"]
    assert check["refinement"] == "verified"
    assert check["body"] == ("verified" if ok else "error")
    wire_hash = proof["boogie_source_sha256"]
    wire = scratch / (wire_hash + ".bpl")
    assert digest(wire) == wire_hash
    data = wire.read_text()
    for marker in (check["body_procedure"], check["refinement_procedure"]):
        assert f"procedure {marker}(" in data
    assert "arg_0 <= 7" in data and "((-7) <= arg_0)" in data
    assert "quotient(arg_0, 2)" in data and "result_error == 0" in data
    assert "(result_value + result_value)" in data
    assert all(f"result_value == {value}" in data for value in ("(-4)", "(-2)", "0", "2", "4"))
    (captures / (variant + ".bpl")).write_text(data)

    commit = client.call("commit_workspace", scope(workspace), succeeds=ok)
    ids = workspace["identities"]
    address = {"snapshot_id": commit["snapshot_id"]} if ok else {"workspace_id": workspace["workspace_id"]}
    graph = client.call("inspect_spg", address)["tables"]
    exact = graph["functions"][ids["sum"]]
    assert exact["canonicalBody"] == body and exact["providedContractHash"] == ids["rounding_contract"]
    api = graph["interfaces"][ids["api"]]
    assert api["publicContractHash"] == ids["rounding_contract"]
    actual_rules = [{"kind": row["kind"], "predicate": row["predicate"]["expression"]}
                    for row in graph["contract_rules"].values() if row["contractHash"] == ids["rounding_contract"]]
    assert sorted(actual_rules, key=str) == sorted(rules, key=str)
    selection, = graph["bindings"].values()
    assert (selection["interfaceHash"], selection["implHash"]) == (ids["api"], ids["sum"])
    case = {"verdict": proof["status"], "wire_sha256": wire_hash, "ids": ids,
            "selected": selection, "procedure_check": check}
    if not ok:
        assert commit["code"] == "VerificationFailed"
        witnesses = [row for row in check["body_counterexamples"] if row["status"] == "confirmed-source"]
        assert witnesses
        for witness in witnesses:
            arguments = witness["arguments"]
            assert (arguments["n"], witness["observed_outcome"]["value"]) in changed
        case["publication"] = commit["code"]
        return case
    case["native"] = {}
    for mode, optimize in (("O0", False), ("O3", True)):
        native = client.call("build_package", {"snapshot_id": commit["snapshot_id"], "target": "linux-x86_64",
                             "artifact_kind": "c_shared", "optimize": optimize})
        so = Path(native["artifact"])
        library = ctypes.CDLL(str(so))
        fn = library.llmlang_c_pob018_round
        fn.argtypes = (ctypes.c_int64,)
        fn.restype = ctypes.c_int64
        data = [[n, fn(n)] for n, _ in expected]
        assert data == expected
        case["native"][mode] = {"sha256": digest(so), "bytes": so.stat().st_size,
                               "status": native["verification_status"], "observations": data}
        so.unlink()
    return case


def main():
    """Pin all actual inputs and preserve complete replay observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "capture"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    pins = {}
    for path in (CASE, CAPTURE, f"{SUITE}/mcp_e2e.py", f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"):
        raw = subprocess.check_output(["git", "-C", root, "show", BASELINE + ":" + path])
        assert raw == (root / path).read_bytes()
        pins[path] = sha256(raw).hexdigest()
    assert digest(args.server) == SERVER_SHA256
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only",
                                        SERVER_SOURCE, BASELINE, "--", "draft/src/server",
                                        "draft/src/library", "draft/build/server/Cargo.lock"])
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons

    bodies = json.loads((HERE / "bodies.json").read_text())
    expected = [[n, min(range(-5, 6), key=lambda k: (abs(Fraction(n, 2) - k), k % 2))]
                for n in range(-7, 8)]
    changed = []
    for numerator, rounded in expected:
        away = (-1 if numerator < 0 else 1) * ((abs(numerator) + 1) // 2)
        if away != rounded:
            changed.append((numerator, away))
    assert [n for n, _ in changed] == [-5, -1, 1, 5]
    args.capture.mkdir()
    verifiers = {name: digest(Path(os.environ[name])) for name in ("BOOGIE", "Z3")}
    results = {}
    try:
        with TemporaryDirectory(prefix="llmlang-pob018-") as directory:
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": directory, "TMPDIR": directory}):
                with server(args.server, Path(directory) / "catalog") as client:
                    for variant in ("reference", "mutant"):
                        body = bodies[variant]["canonicalBody"]
                        workspace, rules = author(client, variant, body)
                        results[variant] = case_observations(client, workspace, variant, body, rules,
                                                             expected, changed, Path(directory), args.capture)
    finally:
        shutdown_suite_daemons()
    print(json.dumps({"baseline": BASELINE, "server_source": SERVER_SOURCE,
                      "sources": pins, "server": SERVER_SHA256, "verifiers": verifiers, "python": platform.python_version(),
                      "bodies": digest(HERE / "bodies.json"), "checker": digest(Path(__file__)),
                      "oracle_mutant_disagreements": changed, "results": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
