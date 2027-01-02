"""Observe the complete POB-012 domain through ordinary proof and native routes."""

import argparse
import ctypes
from hashlib import sha256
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
BASELINE = PROTOCOL["baseline"]
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
CASE = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/cases/POB-012.json"
SUITE = "draft/build/server/tests"
SIGNATURE = "(a: I64, b: I64) -> I64"


def digest(path):
    """Identify the exact file bytes used in the replay."""
    return sha256(path.read_bytes()).hexdigest()


def author(client, variant, body):
    """Use the same exact provided and public contracts for both bodies."""
    from mcp_e2e import apply_request, local

    workspace = client.call("create_package", {"name": "pob012_" + variant, "language_version": "2.5.8.1.1"})
    within = "(-8 <= a + b and a + b <= 7)"
    outside = "(a + b < -8 or a + b > 7)"
    rules = [
        {"kind": "requires", "predicate": "-8 <= a <= 7"},
        {"kind": "requires", "predicate": "-8 <= b <= 7"},
        {"kind": "ensures", "predicate": f"({within} and result == a + b) or ({outside} and result == 8)"},
    ]
    ops = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "sum_contract", "rules": rules},
        {"op": "put_function", "id": "sum", "signature": SIGNATURE, "canonical_body": body,
         "provided_contract": local("sum_contract")},
        {"op": "put_interface", "id": "api", "name": "checked_sum", "public_contract": local("sum_contract")},
        {"op": "bind", "interface": local("api"), "implementation": local("sum"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob012_add"}},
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
    assert "arg_0 <= 7" in data and "arg_1 <= 7" in data
    assert "((-8) <= arg_0)" in data and "((-8) <= arg_1)" in data
    assert "result_value == 8" in data and "result_value == (arg_0 + arg_1)" in data
    assert "result_error == 0" in data
    (captures / (variant + ".bpl")).write_text(data)

    commit = client.call("commit_workspace", scope(workspace), succeeds=ok)
    ids = workspace["identities"]
    address = {"snapshot_id": commit["snapshot_id"]} if ok else {"workspace_id": workspace["workspace_id"]}
    graph = client.call("inspect_spg", address)["tables"]
    exact = graph["functions"][ids["sum"]]
    assert exact["canonicalBody"] == body and exact["providedContractHash"] == ids["sum_contract"]
    api = graph["interfaces"][ids["api"]]
    assert api["publicContractHash"] == ids["sum_contract"]
    actual_rules = [{"kind": row["kind"], "predicate": row["predicate"]["expression"]}
                    for row in graph["contract_rules"].values() if row["contractHash"] == ids["sum_contract"]]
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
            assert (arguments["a"], arguments["b"], witness["observed_outcome"]["value"]) in changed
        case["publication"] = commit["code"]
        return case
    case["native"] = {}
    for mode, optimize in (("O0", False), ("O3", True)):
        native = client.call("build_package", {"snapshot_id": commit["snapshot_id"], "target": "linux-x86_64",
                             "artifact_kind": "c_shared", "optimize": optimize})
        so = Path(native["artifact"])
        library = ctypes.CDLL(str(so))
        fn = library.llmlang_c_pob012_add
        fn.argtypes = (ctypes.c_int64, ctypes.c_int64)
        fn.restype = ctypes.c_int64
        data = [[a, b, fn(a, b)] for a, b, _ in expected]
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
    expected = [[a, b, a + b if -8 <= a + b <= 7 else 8] for a, b in product(range(-8, 8), repeat=2)]
    changed = [(a, b, (a + b + 8) % 16 - 8) for a, b, result in expected if result == 8]
    assert len(expected) == 256 and len(changed) == 64
    args.capture.mkdir()
    verifiers = {name: digest(Path(os.environ[name])) for name in ("BOOGIE", "Z3")}
    results = {}
    try:
        with TemporaryDirectory(prefix="llmlang-pob012-") as directory:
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
                      "oracle_overflows": changed, "results": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
