"""Observe ordinary POB-040 scanner events and independent scalar proof projections."""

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
BODIES = {name: row["canonicalBody"] for name, row in json.loads((HERE / "bodies.json").read_text()).items()}
BENCHMARK = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
PREVIOUS = BENCHMARK + "/POB-037-COMMIT-MARKER"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
TESTS = "draft/build/server/tests"
SERVER = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
INPUTS = tuple(product(range(6), range(4)))
EDIT = "2.5.8.1.1"
O1 = "((128 * n <= result) and (result < 128 * (n + 1)))"
O2 = "result <= 130 * n"
SIGNATURE = "(n: I64, cost: I64) -> I64"
PHASES = {
    "accepted": (("summary_reference", True), ("summary_fold", True), ("summary_rescan", False)),
    "refused": (("summary_rescan", True),),
}


def digest(data):
    """Name exact transport and produced artifact bytes."""
    return sha256(data).hexdigest()


def run(arguments, **kwargs):
    """Bound each local subtool."""
    return subprocess.check_output(arguments, timeout=30, **kwargs)


def contract(name, full):
    """Generate explicit admitted-domain and independent count/work constraints."""
    requires = ("0 <= n <= 5", "0 <= cost <= 2")
    ensures = (O1, O2) if full else (O1,)
    return {"op": "put_contract", "id": name,
            "rules": [{"kind": kind, "predicate": predicate}
                      for kind, values in (("requires", requires), ("ensures", ensures))
                      for predicate in values]}


def declaration(name, signature, goal, *, export=False):
    """Use the stock authoring fixture's provided and public binding actions."""
    from c_import_target import binding

    result = [
        {"op": "put_function", "id": name, "signature": signature,
         "canonical_body": BODIES[name], "provided_contract": goal},
        *binding(name, exported=export),
    ]
    for item in result:
        if item["op"] == "put_interface":
            item["public_contract"] = goal
    return result


def author(client, label, contents):
    """Author scalar subjects that state exact O1 and O2 or truthful O1 alone."""
    from mcp_e2e import apply_request, local

    root = client.call("create_package", {"name": "pob040_" + label, "language_version": EDIT})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for name, full in contents:
        goal = name + "_contract"
        operations.extend([contract(goal, full), *declaration(name, SIGNATURE, local(goal))])
    return client.call("apply_change_set", apply_request(root["workspace_id"], 0, label, operations))


def graph(client, workspace, contents, location):
    """Check exact ordinary source and provided/public obligations after selection."""
    ids = workspace["identities"]
    tables = client.call("inspect_spg", location)["tables"]
    result = {}
    for name, full in contents:
        implementation, interface, claim = (ids[key] for key in (name, name + "_api", name + "_contract"))
        row = tables["functions"][implementation]
        binding, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
        assert binding["implHash"] == implementation
        assert row["canonicalBody"] == BODIES[name]
        assert row["providedContractHash"] == tables["interfaces"][interface]["publicContractHash"] == claim
        rules = [row for row in tables["contract_rules"].values() if row["contractHash"] == claim]
        assert {(row["kind"], row["predicate"]["expression"]) for row in rules} == {
            (row["kind"], row["predicate"]) for row in contract(name, full)["rules"]
        }
        result[name] = {"implementation": implementation, "interface": interface,
                        "contract": claim, "rules": rules, "body": row["canonicalBody"]}
    return result


def author_scanners(client, observer):
    """Publish real loop subjects with their own plain foreign observation boundary."""
    from c_import_target import EDITION, PLAIN, VERSION, binding, declaration as foreign
    from mcp_e2e import apply_request, local

    assert EDITION == EDIT
    root = client.call("create_package", {"name": "pob040_native", "language_version": EDIT})
    operations = [VERSION, PLAIN, foreign("observe", "pob040_event", observer),
                  *binding("observe", target=True)]
    for name in ("reference", "fold", "rescan"):
        operations.extend(declaration(name, SIGNATURE, local("plain"), export=True))
    operations.extend(declaration("read", "(selector: I32) -> I32", local("plain"), export=True))
    return client.call("apply_change_set", apply_request(root["workspace_id"], 0, "scanners", operations))


def exports(library, name, returns, operands):
    """Read the generated C export with the exact ABI operand widths."""
    entry = getattr(library, "llmlang_c_" + name)
    entry.argtypes = operands
    entry.restype = returns
    return entry


def execute_scanners(client, scratch):
    """Record native scanner outputs and observer event history after each separate call."""
    from c_import_target import make_archive
    from mcp_e2e import scope

    observer = make_archive(scratch, "pob040_observer", (HERE / "observer.c").read_text(), "-O2")
    authored = author_scanners(client, observer)
    ordinary = client.call("verify_workspace", scope(authored))["report"]
    assert ordinary["ok"]
    report = ordinary["report"]
    foreign = [row for row in report["primitive_boundaries"] if row["primitive"] == "c_import"]
    assert len(foreign) == 1 and foreign[0]["status"] == "ASSUMED"
    assert not report.get("checks") and not report.get("sequence_checks")
    package = client.call("commit_workspace", scope(authored))
    resolved = client.call("inspect_spg", {"snapshot_id": package["snapshot_id"]})["tables"]["functions"]
    sources = {}
    for name in ("reference", "fold", "rescan", "read"):
        implementation = authored["identities"][name]
        assert resolved[implementation]["canonicalBody"] == {"source": BODIES[name]}
        sources[name] = implementation
    client.install_archives(observer)
    built = client.call("build_package", {"snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": True})
    artifact, header = (Path(built[key]) for key in ("artifact", "header"))
    assert built["verification_status"] == "unchecked" and artifact.stat().st_size < 5 * 1024 * 1024
    imported, = built["native_imports"].values()
    assert imported["symbol"] == "pob040_event" and imported["library"] == "pob040_observer"
    library = ctypes.CDLL(str(artifact))
    event = exports(library, "read", ctypes.c_int32, (ctypes.c_int32,))
    rows = {}
    for name in ("reference", "fold", "rescan"):
        scanner = exports(library, name, ctypes.c_int64, (ctypes.c_int64, ctypes.c_int64))
        rows[name] = []
        for n, cost in INPUTS:
            result = scanner(n, cost)
            count = event(-2)
            assert 0 <= count <= 30 and result >= 0
            events = [event(-3 - index) for index in range(count)]
            rows[name].append({"input": [n, cost], "packed": result, "events": events})
    observations = {"rows": rows, "scanner_source_identities": sources,
                    "foreign_observer": foreign[0], "ordinary_verification": report["status"],
                    "artifact_verification": built["verification_status"], "header": header.read_text(),
                    "elf_bytes": artifact.stat().st_size, "elf_sha256": digest(artifact.read_bytes()),
                    "observer_archive_sha256": digest(observer.read_bytes()), "native_import": imported}
    artifact.unlink()
    header.unlink()
    return observations


def replay(args, scratch):
    """Compare independently verified arithmetic summaries with ordinary native event outcomes."""
    from mcp_e2e import scope, server, shutdown_suite_daemons

    captured = scratch / "boogie"
    captured.mkdir()
    env = {"BOOGIE": str(args.checkout / CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
           "LLMLANG_BPL_CAPTURE": str(captured), "RUSTC": str(args.rustc), "Z3": str(args.z3)}
    shared = runpy.run_path(str(args.checkout / PREVIOUS / "check.py"))
    scalar = {}
    try:
        with patch.dict(os.environ, env), server(args.server, scratch / "catalog") as client:
            for label, contents in PHASES.items():
                subject = author(client, label, contents)
                observation = shared["verify"](client, subject, captured, args.archive, label)
                accepted = label == "accepted"
                assert observation["ok"] == accepted
                committed = client.call("commit_workspace", scope(subject), succeeds=accepted)
                if accepted:
                    location = {"snapshot_id": committed["snapshot_id"]}
                else:
                    assert committed["code"] == "VerificationFailed"
                    location = {"workspace_id": subject["workspace_id"]}
                observation["admission"] = "published" if accepted else committed["code"]
                observation["graph"] = graph(client, subject, contents, location)
                scalar[label] = observation
            native = execute_scanners(client, scratch)
    finally:
        shutdown_suite_daemons()
    return {"scalar": scalar, "native": native}


def main():
    """Pin the maintained Toolchain and public benchmark grounding inputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", "server", "rustc", "boogie", "z3", "archive"):
        parser.add_argument(key, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    sources = {}
    for path in (CAPTURE, PROTOCOL["benchmark"], BENCHMARK + "/composed_oracles.py",
                 BENCHMARK + "/POB015-DEFINED-DIVISION-01/check.py", PREVIOUS + "/check.py",
                 PREVIOUS + "/audit.py", f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
                 f"{TESTS}/c_import_target.py", "draft/build/server/mcp_client.py"):
        exact = run(["git", "-C", args.checkout, "show", BASELINE + ":" + path])
        assert exact == (args.checkout / path).read_bytes()
        sources[path] = digest(exact)
    assert not run(["git", "-C", args.checkout, "diff", "--name-only", SERVER, BASELINE, "--",
                    "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    tools = {name: digest(getattr(args, name).read_bytes()) for name in ("server", "rustc", "boogie", "z3")}
    assert tools["server"] == SERVER_SHA
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    args.archive.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="llmlang-pob040-") as temporary:
        observations = replay(args, Path(temporary))
    print(json.dumps({"baseline": BASELINE, "sources": sources, "tools": tools,
                      "versions": {"python": sys.version.split()[0],
                                   "cc": run(["cc", "--version"], text=True).splitlines()[0],
                                   "rustc": run([args.rustc, "--version"], text=True).strip(),
                                   "z3": run([args.z3, "--version"], text=True).strip()},
                      "input_sha256": {name: digest((HERE / name).read_bytes()) for name in
                                       ("protocol.json", "bodies.json", "check.py", "observer.c")},
                      "ordinary": observations}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
