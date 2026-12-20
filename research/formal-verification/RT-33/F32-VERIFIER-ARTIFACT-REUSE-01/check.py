"""Compare ordinary F32 verification reuse when actual same-version Z3 artifacts change."""

import argparse
from hashlib import sha256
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
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SOLVERS = {
    "A": "3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc",
    "B": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
}
TESTS = "draft/build/server/tests"
WORDS = (0, 0x80000000, 1, 0x007fffff, 0x3f800000, 0x7f7fffff,
         0x7f800000, 0xff800000, 0x7fc00001, 0xffc00001)


def digest(path):
    """Identify exact input bytes."""
    return sha256(path.read_bytes()).hexdigest()


def read_proof(client, request):
    """Retain scoped roles and actual production solver counts."""
    from mcp_e2e import read_object

    result = client.call("verify_workspace", request)
    report = result["report"]["report"]
    assert report["status"] == "VERIFIED" and result["report"]["ok"]
    assert report["floating_solver"] == {"name": "Z3", "version": "4.13.3"}
    checks = {row["kind"]: row for row in report["floating_checks"]}
    assert set(checks) == {"body_conformance", "public_refinement"}
    assert all(row["status"] == "VERIFIED" for row in checks.values())
    root = f"llmlang://workspace/{request['workspace_id']}/object"
    runs = []
    for run_id in result["run_ids"]:
        run = read_object(client, f"{root}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{root}/verification_obligations/{run['obligation_hash']}")["row"]
        runs.append({"status": run["status"], "obligation": obligation})
    return {"roles": checks, "runs": sorted(runs, key=lambda row: row["obligation"]["kind"]),
            "solver": report["floating_solver"], "direct_checks": result["cache_stats"]["direct_z3_checks_started"]}


def ordinary(server_executable, root, tools):
    """Exercise actual executables on the same request, then run independent fresh states."""
    from mcp_e2e import server
    from solver_recovery_target import author

    selected = root / "selected"
    pending = root / "selected.new"
    selected.symlink_to(tools["A"])
    rows = {}
    with patch.dict(os.environ, {"Z3": str(selected)}):
        with server(server_executable, root / "shared") as client:
            request = author(client)
            for label, solver in (("fresh_A", "A"), ("repeat_A", "A"), ("switch_B", "B"),
                                  ("repeat_B", "B"), ("return_A", "A")):
                if selected.resolve() != tools[solver]:
                    pending.symlink_to(tools[solver])
                    pending.replace(selected)
                assert digest(selected) == SOLVERS[solver]
                rows[label] = read_proof(client, request)
            commit = client.call("commit_workspace", request)
            assert commit["snapshot_id"]
        for label, binary in tools.items():
            with patch.dict(os.environ, {"Z3": str(binary)}):
                with server(server_executable, root / ("isolated-" + label)) as client:
                    rows["isolated_" + label] = read_proof(client, author(client))

    first = rows["fresh_A"]
    for row in rows.values():
        assert row["runs"] == first["runs"]
    for label in ("fresh_A", "switch_B", "isolated_A", "isolated_B"):
        assert rows[label]["direct_checks"] > 0, (label, rows[label])
        assert all(not role.get("reused") for role in rows[label]["roles"].values())
    for label in ("repeat_A", "repeat_B"):
        assert rows[label]["direct_checks"] == 0
        assert all(role.get("reused") for role in rows[label]["roles"].values())
    return {"previews": rows, "ordinary_publication": "published"}


def traced(server_executable, root, tools, queries):
    """Use disposable forwarding processes to capture the actual assertion transport."""
    from mcp_e2e import server
    from solver_recovery_target import author

    wrapper = root / "forward-z3"
    wrapper.write_text('#!/bin/bash\nset -o pipefail\ntee "$PROBE_STREAMS/$$" | "$PROBE_SOLVER" "$@"\n')
    wrapper.chmod(0o700)
    results = {}
    for label, solver in tools.items():
        streams = root / ("streams-" + label)
        streams.mkdir()
        with patch.dict(os.environ, {"Z3": str(wrapper), "PROBE_STREAMS": str(streams),
                                     "PROBE_SOLVER": str(solver)}):
            with server(server_executable, root / ("captured-" + label)) as client:
                results[label] = read_proof(client, author(client))
        raw, = [path.read_bytes() for path in streams.iterdir() if b"(check-sat)" in path.read_bytes()]
        (queries / (label + ".smt2")).write_bytes(raw)
    normalized = [re.sub(rb"(?m)^\(set-option :timeout [0-9]+\)$", b"(set-option :timeout OBSERVED)",
                         (queries / (label + ".smt2")).read_bytes()) for label in tools]
    assert normalized[0] == normalized[1]
    return results


def independently_replay(tools, queries):
    """Recheck direct replies and grounded identity, guard polarity and mutation outcomes."""
    checked = {}
    for label, solver in tools.items():
        query = queries / (label + ".smt2")
        exact = query.read_text()
        replies = subprocess.check_output([solver, query], text=True)
        problems = [part.split("(check-sat)", 1)[0] for part in exact.split("(reset)")[1:]
                    if "(check-sat)" in part]
        feasibility = [
            part for part in problems
            if "(declare-const v0 (_ BitVec 32))" in part and "(define-fun v2 () Bool true)" in part and part.count("(assert ") == 1
        ]
        violation = [
            part for part in problems
            if "(declare-const v0 (_ BitVec 32))" in part and "(define-fun v4 () Bool (= v0 v0))" in part
            and "(define-fun v5 () Bool (not v4))" in part and "(assert v5)" in part
        ]
        assert len(violation) == 1 and feasibility
        sources = [(feasibility[0], "sat"), (violation[0], "unsat"),
                   (violation[0].replace("(= v0 v0)", "(= v0 (bvxor v0 #x00000001))"), "sat")]
        probes = []
        for word in WORDS:
            assert word ^ 1 != word
            actual = []
            for source, expected in sources:
                fixed = source + f"(assert (= v0 #x{word:08x}))\n(check-sat)\n"
                result = subprocess.check_output([solver, "-in", "-smt2"], input=fixed, text=True).strip()
                assert result == expected, (label, word, result, expected)
                actual.append(result)
            probes.append({"raw_word": word, "dispositions": actual})
        checked[label] = {"smt_sha256": digest(query), "exact_replies": replies.splitlines(), "probes": probes}
    return checked


def main():
    """Pin all reused sources and capture independent Toolchain observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("server", type=Path)
    parser.add_argument("solver_a", type=Path)
    parser.add_argument("solver_b", type=Path)
    parser.add_argument("queries", type=Path)
    args = parser.parse_args()
    checkout = args.checkout.resolve()
    dependencies = (PROTOCOL["fixture"], PROTOCOL["prior"], f"{TESTS}/mcp_e2e.py",
                    f"{TESTS}/mcp_test_daemon.py", "draft/build/server/mcp_client.py")
    hashes = {}
    for relative in dependencies:
        exact = subprocess.check_output(["git", "-C", checkout, "show", PROTOCOL["baseline"] + ":" + relative])
        assert exact == (checkout / relative).read_bytes()
        hashes[relative] = sha256(exact).hexdigest()
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", SERVER_SOURCE,
                                        PROTOCOL["baseline"], "--", "draft/src/server", "draft/src/library",
                                        "draft/build/server/Cargo.lock"])
    assert digest(args.server) == SERVER_SHA
    tools = {"A": args.solver_a.resolve(), "B": args.solver_b.resolve()}
    assert {label: digest(binary) for label, binary in tools.items()} == SOLVERS
    sys.path.insert(0, str(checkout / TESTS))
    from mcp_e2e import shutdown_suite_daemons

    try:
        with TemporaryDirectory(prefix="llmlang-f32-artifact-") as temporary:
            root = Path(temporary)
            args.queries.mkdir(exist_ok=True)
            direct = ordinary(args.server.resolve(), root, tools)
            captured = traced(args.server.resolve(), root, tools, args.queries)
            probes = independently_replay(tools, args.queries)
    finally:
        shutdown_suite_daemons()
    print(json.dumps({"baseline": PROTOCOL["baseline"], "pinned_sources": hashes,
                      "runner_sha256": digest(Path(__file__)), "server_sha256": SERVER_SHA,
                      "solver_artifacts": SOLVERS, "python": platform.python_version(),
                      "direct": direct, "captured": captured, "query_checks": probes},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
