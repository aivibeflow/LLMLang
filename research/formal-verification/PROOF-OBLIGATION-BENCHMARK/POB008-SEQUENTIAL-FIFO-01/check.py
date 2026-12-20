"""Replay all original sequential FIFO histories through ordinary native steps."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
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
CASE = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/cases/POB-008.json"
SUITE = "draft/build/server/tests"


def digest(path):
    """Identify exact bytes used in the comparison."""
    return sha256(path.read_bytes()).hexdigest()


def pack(queue):
    """Convert the independent sequence state to the declared decimal representation."""
    return sum((value + 1) * 10 ** place for place, value in enumerate(queue))


def step(queue, op, newest=False):
    """Match a dequeue to the selected enqueue under the reference or mutant rule."""
    if op < 2:
        return (*queue, op), 0
    if not queue:
        return queue, 1
    position = len(queue)-1 if newest else 0
    return queue[:position] + queue[position+1:], queue[position] + 2


def relation():
    """Enumerate all admitted single steps separately from the packed source algorithm."""
    rows = {}
    for count in range(5):
        for queue in product(range(2), repeat=count):
            for op in ([2] if count == 4 else [0, 1, 2]):
                next_queue, response = step(queue, op)
                rows[pack(queue), op] = pack(next_queue) * 4 + response
    assert len(rows) == 61
    cases = [f"(q == {q} and op == {op})" for q, op in rows]
    expected = [f"({subject} and result == {value})" for subject, value in zip(cases, rows.values(), strict=True)]
    return rows, [{"kind": "requires", "predicate": " or ".join(cases)},
                  {"kind": "ensures", "predicate": " or ".join(expected)}]


def author(client, name, body, rules):
    """Author the exact transition and claimed table with the normal server."""
    from mcp_e2e import apply_request, local

    ws = client.call("create_package", {"name": "pob008_" + name, "language_version": "2.5.8.1.1"})
    return client.call("apply_change_set", apply_request(ws["workspace_id"], 0, "author-queue", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "table", "rules": rules},
        {"op": "put_function", "id": "queue_step", "signature": "(q: I64, op: I64) -> I64",
         "canonical_body": body, "provided_contract": local("table")},
        {"op": "put_interface", "id": "api", "name": "queue_step", "public_contract": local("table")},
        {"op": "bind", "interface": local("api"), "implementation": local("queue_step"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob008_step"}},
    ]))


def traces(invoke=None, newest=False):
    """Replay each history with an independent list model and an optional native step."""
    reports = []
    for size in range(5):
        for history in product(range(3), repeat=size):
            queue = ()
            observed = []
            for op in history:
                before = pack(queue)
                queue, reply = step(queue, op, newest)
                expected = 4 * pack(queue) + reply
                if invoke is not None:
                    assert invoke(before, op) == expected, (history, before, op, expected)
                observed.append({"reply": reply, "queue": queue})
            reports.append({"history": history, "steps": observed})
    assert len(reports) == 121
    return reports


def replay(client, bodies, scratch, captures):
    """Check the chosen backend, selected artifact and exact wrong-order refusal."""
    from mcp_e2e import scope

    table, rules = relation()
    reference = traces()
    mutant = traces(newest=True)
    changed = [row["history"] for row, bad in zip(reference, mutant, strict=True) if row != bad]
    assert changed
    profiles = {}
    for name, body in bodies.items():
        ws = author(client, name, body, rules)
        response = client.call("verify_workspace", scope(ws))["report"]
        report = response["report"]
        verified = name == "reference"
        assert response["ok"] is verified and report["status"] == ("VERIFIED" if verified else "REJECTED")
        row, = report["checks"]
        assert row["refinement"] == "verified"
        assert row["body"] == ("verified" if verified else "error")
        wire = scratch / (report["boogie_source_sha256"] + ".bpl")
        assert digest(wire) == report["boogie_source_sha256"]
        text = wire.read_text()
        for label in ("body_procedure", "refinement_procedure"):
            assert f"procedure {row[label]}(" in text
        for (state, op), packed in table.items():
            assert f"arg_0 == {state}" in text and f"arg_1 == {op}" in text and f"result_value == {packed}" in text
        (captures / (name + ".bpl")).write_text(text)

        committed = client.call("commit_workspace", scope(ws), succeeds=verified)
        target = {"snapshot_id": committed["snapshot_id"]} if verified else {"workspace_id": ws["workspace_id"]}
        stored = client.call("inspect_spg", target)["tables"]
        ids = ws["identities"]
        assert stored["functions"][ids["queue_step"]]["canonicalBody"] == body
        assert stored["functions"][ids["queue_step"]]["providedContractHash"] == ids["table"]
        assert stored["interfaces"][ids["api"]]["publicContractHash"] == ids["table"]
        profiles[name] = {"subject": ids, "wire_sha256": digest(wire), "proof": row}
        if verified:
            for mode, optimize in (("O0",False),("O3",True)):
                built = client.call("build_package", {"snapshot_id": committed["snapshot_id"],
                                    "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": optimize})
                path = Path(built["artifact"])
                lib = ctypes.CDLL(str(path))
                call = lib.llmlang_c_pob008_step
                call.argtypes, call.restype = (ctypes.c_int64, ctypes.c_int64), ctypes.c_int64
                observed = traces(call)
                assert observed == reference
                profiles[name][mode] = {"elf_sha256": digest(path), "elf_bytes": path.stat().st_size,
                                        "artifact_status": built["verification_status"],
                                        "observation_sha256": sha256(json.dumps(observed).encode()).hexdigest()}
                path.unlink()
        else:
            assert committed["code"] == "VerificationFailed"
            witnesses = [item for item in row["body_counterexamples"] if item["status"] == "confirmed-source"]
            assert witnesses
            for witness in witnesses:
                q, op = witness["arguments"]["q"], witness["arguments"]["op"]
                unpacked = tuple(int(ch)-1 for ch in reversed(str(q))) if q else ()
                remaining, reply = step(unpacked, op, newest=True)
                actual = witness["observed_outcome"]["value"]
                assert actual == 4 * pack(remaining) + reply != table[q, op]
    assert sum(len(row["steps"]) for row in reference) == 426
    return {"profiles": profiles, "history_reference": reference, "mutant_disagreeing_histories": changed,
            "table": [[q, op, value] for (q, op), value in table.items()]}


def main():
    """Pin exact input bytes and run the existing verification routes."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "captures"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    root = args.checkout.resolve()
    assert digest(args.server) == SERVER
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, PIN, "--",
                                        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    sources = {}
    for path in (CASE, CAPTURE, f"{SUITE}/mcp_e2e.py", f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"):
        raw = subprocess.check_output(["git", "-C", root, "show", PIN + ":" + path])
        assert raw == (root / path).read_bytes()
        sources[path] = sha256(raw).hexdigest()
    bodies = {name: record["canonicalBody"] for name, record in json.loads((HERE / "bodies.json").read_text()).items()}
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons
    args.captures.mkdir()
    try:
        with TemporaryDirectory(prefix="llmlang-pob008-") as directory:
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": directory, "TMPDIR": directory}):
                with server(args.server, Path(directory) / "catalog") as client:
                    results = replay(client, bodies, Path(directory), args.captures)
    finally:
        shutdown_suite_daemons()
    print(json.dumps({"baseline": PIN, "server": SERVER, "sources": sources,
                      "verifiers": {name: digest(Path(os.environ[name])) for name in ("BOOGIE", "Z3")},
                      "protocol": digest(HERE / "protocol.json"), "bodies": digest(HERE / "bodies.json"),
                      "checker": digest(Path(__file__)), **results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
