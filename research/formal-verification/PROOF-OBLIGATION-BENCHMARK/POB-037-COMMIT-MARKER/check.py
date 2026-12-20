"""Rehearse actual SQLite process cuts and ordinary packed recovery verification."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BASELINE = PROTOCOL["baseline"]
BODIES = {variant: row["canonicalBody"] for variant, row in json.loads((HERE / "bodies.json").read_text()).items()}
BENCHMARK = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
TESTS = "draft/build/server/tests"
SERVER = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
O1 = "((cut == 2 and result >= 4) or (cut < 2 and result < 4))"
O2 = "((cut == 2 and result == prior + 5) or (cut < 2 and result == prior))"
INPUTS = tuple(product((0, 1), range(3), range(3)))


def run(arguments, **kwargs):
    """Bound a subtool execution and propagate failure."""
    return subprocess.check_output(arguments, timeout=20, **kwargs)


def digest(data):
    """Name exact observed bytes."""
    return sha256(data).hexdigest()


def measure_storage(scratch):
    """Execute every registered process cut and read it back in a fresh process."""
    rows = []
    for flag, old, cut in INPUTS:
        path = scratch / "case.sqlite"
        child = [sys.executable, "-B", HERE / "sqlite_fixture.py"]
        written = subprocess.run([*child, "write", path, str(flag), str(old), str(cut)],
                                 capture_output=True, timeout=5)
        assert written.returncode == 40 + cut and not written.stdout and not written.stderr, written
        observed = json.loads(run([*child, "read", path]))
        assert observed["integrity"] == "ok"
        rows.append({"input": [flag, old, cut], "writer_exit": written.returncode, "read_only_sqlite": observed})
        path.unlink()
    return rows


def contract(name, full):
    """Keep the benchmark admission flag and both exact relational targets explicit."""
    predicates = [{"kind": "requires", "predicate": "durable == 1"},
                  {"kind": "requires", "predicate": "0 <= prior <= 2"},
                  {"kind": "requires", "predicate": "0 <= cut <= 2"},
                  {"kind": "ensures", "predicate": O1}]
    if full:
        predicates.append({"kind": "ensures", "predicate": O2})
    return {"op": "put_contract", "id": name + "_contract", "rules": predicates}


def author(client, label, cases):
    """Use ordinary package authoring and C-facing binding entries."""
    from mcp_e2e import apply_request, local

    root = client.call("create_package", {"name": "pob037_" + label, "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for variant, full in cases:
        interface = local(variant + "_api")
        goal = local(variant + "_contract")
        operations.extend([
            contract(variant, full),
            {"op": "put_function", "id": variant, "signature": "(durable: I64, prior: I64, cut: I64) -> I64",
             "canonical_body": BODIES[variant], "provided_contract": goal},
            {"op": "put_interface", "id": interface["local"], "name": variant, "public_contract": goal},
            {"op": "bind", "interface": interface, "implementation": local(variant), "expected_implementation": None},
            {"op": "put_export", "interface": interface, "declaration":
             {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob037_" + variant}},
        ])
    return client.call("apply_change_set", apply_request(root["workspace_id"], 0, label, operations))


def graph(client, workspace, cases, location):
    """Check the resolved source, exact contract roles and selected interface."""
    tables = client.call("inspect_spg", location)["tables"]
    ids = workspace["identities"]
    result = {}
    for variant, full in cases:
        implementation, interface, goal = (ids[name] for name in
                                            (variant, variant + "_api", variant + "_contract"))
        function = tables["functions"][implementation]
        binding, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
        assert binding["implHash"] == implementation
        assert function["canonicalBody"] == BODIES[variant]
        assert function["providedContractHash"] == tables["interfaces"][interface]["publicContractHash"] == goal
        rules = [row for row in tables["contract_rules"].values() if row["contractHash"] == goal]
        assert {(row["kind"], row["predicate"]["expression"]) for row in rules} == {
            (row["kind"], row["predicate"]) for row in contract(variant, full)["rules"]
        }
        result[variant] = {"implementation": implementation, "interface": interface, "contract": goal,
                           "body": function["canonicalBody"], "rules": rules}
    return result


def verify(client, workspace, captured, archive, label):
    """Bind saved ordinary obligation records to the exact compiler request."""
    from mcp_e2e import read_object, scope

    request = scope(workspace)
    response = client.call("verify_workspace", request)
    proof = response["report"]["report"]
    captures = captured / (proof["boogie_source_sha256"] + ".bpl")
    wire = captures.read_bytes()
    assert digest(wire) == proof["boogie_source_sha256"]
    (archive / (label + ".bpl")).write_bytes(wire)
    root = f"llmlang://workspace/{request['workspace_id']}/object"
    evidence = []
    for run_id in response.get("run_ids", []):
        saved = read_object(client, f"{root}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{root}/verification_obligations/{saved['obligation_hash']}")["row"]
        evidence.append({"status": saved["status"], "obligation": obligation})
    return {"ok": response["report"]["ok"], "status": proof["status"], "checks": proof["checks"],
            "wire_sha256": proof["boogie_source_sha256"], "checks_to_subject": proof["identities"],
            "failures": response["failures"],
            "runs": sorted(evidence, key=lambda row: row["obligation"]["obligation_hash"])}


def native(client, accepted):
    """Observe packed projections in one compiled ordinary C shared artifact."""
    build = client.call("build_package", {"snapshot_id": accepted["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": True})
    artifact = Path(build["artifact"])
    header = Path(build["header"])
    assert build["verification_status"] == "unchecked"
    assert artifact.stat().st_size < 5 * 1024 * 1024
    library = ctypes.CDLL(str(artifact))
    rows = {}
    for variant in BODIES:
        entry = getattr(library, "llmlang_c_pob037_" + variant)
        entry.argtypes = [ctypes.c_int64, ctypes.c_int64, ctypes.c_int64]
        entry.restype = ctypes.c_int64
        rows[variant] = [{"input": inputs, "output": entry(*inputs)} for inputs in INPUTS]
    output = {"abi_calls": rows, "elf_sha256": digest(artifact.read_bytes()), "elf_bytes": artifact.stat().st_size,
              "header": header.read_text(), "verification_status": build["verification_status"]}
    artifact.unlink()
    header.unlink()
    return output


def production(args, scratch):
    """Preserve ordinary fixture admission and exact wire replay evidence."""
    from mcp_e2e import scope, server, shutdown_suite_daemons

    capture = scratch / "wires"
    capture.mkdir()
    effects = {"BOOGIE": str(args.checkout / CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
               "LLMLANG_BPL_CAPTURE": str(capture), "Z3": str(args.z3), "RUSTC": str(args.rustc)}
    cases = (("reference", True), ("committed_log", True), ("prepared_only", False))
    negative = (("prepared_only", True),)
    try:
        with patch.dict(os.environ, effects), server(args.server, scratch / "catalog") as client:
            correct = author(client, "admitted", cases)
            refused = author(client, "refused", negative)
            admissible = verify(client, correct, capture, args.archive, "admitted")
            rejected = verify(client, refused, capture, args.archive, "refused")
            assert admissible["ok"] and admissible["status"] == "VERIFIED"
            assert not rejected["ok"] and rejected["status"] in ("REJECTED", "UNKNOWN")
            good = client.call("commit_workspace", scope(correct))
            bad = client.call("commit_workspace", scope(refused), succeeds=False)
            assert bad["code"] == "VerificationFailed"
            graphs = {
                "admitted": graph(client, correct, cases, {"snapshot_id": good["snapshot_id"]}),
                "refused": graph(client, refused, negative, {"workspace_id": refused["workspace_id"]}),
            }
            return {"admitted": admissible, "rejected": rejected, "refused_publication": bad["code"],
                    "graphs": graphs, "native": native(client, good)}
    finally:
        shutdown_suite_daemons()


def main():
    """Measure the stock verification and persisted outcome boundaries on fixed inputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", "server", "rustc", "boogie", "z3", "archive"):
        parser.add_argument(key, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    sources = {}
    for file in (PROTOCOL["benchmark"], BENCHMARK + "/composed_oracles.py", BENCHMARK + "/POB015-DEFINED-DIVISION-01/check.py", CAPTURE,
                 f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"):
        item = run(["git", "-C", args.checkout, "show", BASELINE + ":" + file])
        assert item == (args.checkout / file).read_bytes()
        sources[file] = digest(item)
    assert not run(["git", "-C", args.checkout, "diff", "--name-only", SERVER, BASELINE, "--",
                    "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    tools = {key: digest(getattr(args, key).read_bytes()) for key in ("server", "rustc", "boogie", "z3")}
    assert tools["server"] == SERVER_SHA
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    args.archive.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="llmlang-pob037-") as directory:
        scratch = Path(directory)
        measured = measure_storage(scratch)
        proof = production(args, scratch)
    print(json.dumps({"baseline": BASELINE, "sources": sources, "tools": tools,
                      "versions": {"python": sys.version.split()[0], "sqlite": sqlite3.sqlite_version,
                                   "rustc": run([args.rustc, "--version"], text=True).strip(),
                                   "z3": run([args.z3, "--version"], text=True).strip()},
                      "input_sha256": {name: digest((HERE / name).read_bytes()) for name in
                                       ("protocol.json", "bodies.json", "sqlite_fixture.py", "check.py")},
                      "storage": measured, "ordinary": proof}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
