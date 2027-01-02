"""Replay POB-038 as ordinary checked arithmetic over inert handle coordinates."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BASELINE = PROTOCOL["baseline"]
BODIES = {variant: row["canonicalBody"] for variant, row in json.loads((HERE / "bodies.json").read_text()).items()}
BENCHMARK = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
PREVIOUS = BENCHMARK + "/POB-037-COMMIT-MARKER"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
TESTS = "draft/build/server/tests"
SERVER = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
O1 = "((live == 1 and handle == generation and result >= 0) or ((live == 0 or handle != generation) and result < 0))"
O2 = "((live == 1 and handle == generation and result == generation) or ((live == 0 or handle != generation) and result == -1))"
LIVE_ONLY = "((live == 1 and result == generation) or (live == 0 and result == -1))"
INPUTS = tuple(product((0, 1), range(3), range(3), (0, 1)))
SIGNATURE = "(enabled: I64, handle: I64, generation: I64, live: I64) -> I64"
PROFILES = {
    "admitted": (("reference", "full"), ("paired", "full"), ("live_only", "phase"), ("zero_present", "tag")),
    "refuse_phase": (("live_only", "full"),),
    "refuse_value": (("zero_present", "full"),),
}


def run(arguments, **kwargs):
    """Run one bounded local tool."""
    return subprocess.check_output(arguments, timeout=20, **kwargs)


def digest(data):
    """Name exact ordinary evidence bytes."""
    return sha256(data).hexdigest()


def contract(name, policy):
    """Keep phase-only, admission-only and complete result predicates explicit."""
    requires = ("enabled == 1", "0 <= handle <= 2", "0 <= generation <= 2", "0 <= live <= 1")
    ensures = {"full": (O1, O2), "phase": (LIVE_ONLY,), "tag": (O1,)}[policy]
    return {"op": "put_contract", "id": name + "_contract",
            "rules": [{"kind": kind, "predicate": rule}
                      for kind, rules in (("requires", requires), ("ensures", ensures))
                      for rule in rules]}


def author(client, label, profiles):
    """Use ordinary typed declarations and exact provided/public contract identities."""
    from mcp_e2e import apply_request, local

    root = client.call("create_package", {"name": "pob038_" + label, "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for variant, policy in profiles:
        interface = local(variant + "_api")
        goal = local(variant + "_contract")
        operations.extend([
            contract(variant, policy),
            {"op": "put_function", "id": variant, "signature": SIGNATURE,
             "canonical_body": BODIES[variant], "provided_contract": goal},
            {"op": "put_interface", "id": interface["local"], "name": variant, "public_contract": goal},
            {"op": "bind", "interface": interface, "implementation": local(variant), "expected_implementation": None},
            {"op": "put_export", "interface": interface, "declaration":
             {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob038_" + variant}},
        ])
    return client.call("apply_change_set", apply_request(root["workspace_id"], 0, label, operations))


def read_graph(client, workspace, profiles, location):
    """Bind exact source, verifier scope, interface and source rules."""
    tables = client.call("inspect_spg", location)["tables"]
    ids = workspace["identities"]
    result = {}
    for variant, policy in profiles:
        implementation, interface, claim = (ids[key] for key in
                                              (variant, variant + "_api", variant + "_contract"))
        row = tables["functions"][implementation]
        signature = tables["function_signatures"][row["functionSignatureHash"]]
        binding, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
        assert signature["functionSignatureContent"] == SIGNATURE and binding["implHash"] == implementation
        assert row["canonicalBody"] == BODIES[variant]
        assert row["providedContractHash"] == claim == tables["interfaces"][interface]["publicContractHash"]
        rules = [row for row in tables["contract_rules"].values() if row["contractHash"] == claim]
        assert {(row["kind"], row["predicate"]["expression"]) for row in rules} == {
            (row["kind"], row["predicate"]) for row in contract(variant, policy)["rules"]
        }
        result[variant] = {"implementation": implementation, "interface": interface, "contract": claim,
                           "body": row["canonicalBody"], "rules": rules, "profile": policy}
    return result


def native(client, package):
    """Observe the complete inert coordinate product through ordinary exported functions."""
    compiled = client.call("build_package", {"snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                                              "artifact_kind": "c_shared", "optimize": True})
    assert compiled["verification_status"] == "unchecked"
    artifact, header = (Path(compiled[key]) for key in ("artifact", "header"))
    assert artifact.stat().st_size < 5 * 1024 * 1024
    dll = ctypes.CDLL(str(artifact))
    observations = {}
    for variant in BODIES:
        symbol = "llmlang_c_pob038_" + variant
        assert symbol in header.read_text()
        call = getattr(dll, symbol)
        call.argtypes = [ctypes.c_int64] * 4
        call.restype = ctypes.c_int64
        observations[variant] = [{"input": row, "output": call(*row)} for row in INPUTS]
    evidence = {"observations": observations, "elf_sha256": digest(artifact.read_bytes()),
                "elf_bytes": artifact.stat().st_size, "header": header.read_text(),
                "verification_status": compiled["verification_status"]}
    artifact.unlink()
    header.unlink()
    return evidence


def replay(args, scratch):
    """Run the maintained publication gate and capture evidence without bypasses."""
    from mcp_e2e import scope, server, shutdown_suite_daemons

    capture = scratch / "boogie"
    capture.mkdir()
    env = {"BOOGIE": str(args.checkout / CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
           "LLMLANG_BPL_CAPTURE": str(capture), "Z3": str(args.z3), "RUSTC": str(args.rustc)}
    previous = runpy.run_path(str(args.checkout / PREVIOUS / "check.py"))
    receipts = {}
    try:
        with patch.dict(os.environ, env), server(args.server, scratch / "catalog") as client:
            for label, profiles in PROFILES.items():
                workspace = author(client, label, profiles)
                observed = previous["verify"](client, workspace, capture, args.archive, label)
                accept = label == "admitted"
                assert observed["ok"] == accept and observed["status"] == ("VERIFIED" if accept else "REJECTED")
                published = client.call("commit_workspace", scope(workspace), succeeds=accept)
                if accept:
                    observed["admission"] = "published"
                    location = {"snapshot_id": published["snapshot_id"]}
                    observed["native"] = native(client, published)
                else:
                    assert published["code"] == "VerificationFailed"
                    observed["admission"] = published["code"]
                    location = {"workspace_id": workspace["workspace_id"]}
                observed["graph"] = read_graph(client, workspace, profiles, location)
                receipts[label] = observed
    finally:
        shutdown_suite_daemons()
    return receipts


def main():
    """Pin the existing Toolchain and its exact maintained inputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "rustc", "boogie", "z3", "archive"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    sources = {}
    for path in (CAPTURE, PROTOCOL["benchmark"], BENCHMARK + "/composed_oracles.py",
                 BENCHMARK + "/POB015-DEFINED-DIVISION-01/check.py", PREVIOUS + "/check.py",
                 PREVIOUS + "/audit.py", "draft/src/server/native_local_tasks.rs",
                 f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"):
        exact = run(["git", "-C", args.checkout, "show", BASELINE + ":" + path])
        assert exact == (args.checkout / path).read_bytes()
        sources[path] = digest(exact)
    assert not run(["git", "-C", args.checkout, "diff", "--name-only", SERVER, BASELINE, "--",
                    "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    tools = {key: digest(getattr(args, key).read_bytes()) for key in ("server", "rustc", "boogie", "z3")}
    assert tools["server"] == SERVER_SHA
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    args.archive.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="llmlang-pob038-") as temporary:
        rows = replay(args, Path(temporary))
    print(json.dumps({"baseline": BASELINE, "sources": sources, "tools": tools,
                      "versions": {"python": sys.version.split()[0],
                                   "rustc": run([args.rustc, "--version"], text=True).strip(),
                                   "z3": run([args.z3, "--version"], text=True).strip()},
                      "input_sha256": {name: digest((HERE / name).read_bytes()) for name in
                                       ("protocol.json", "bodies.json", "check.py")},
                      "ordinary": rows}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
