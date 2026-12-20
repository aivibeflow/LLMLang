"""Rehearse the T51 stale revision discriminator through ordinary MCP publication."""

import argparse
import ctypes
from hashlib import sha256
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
sys.path.insert(0, str(ROOT / "agent-test-tasks"))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons
from t51_control import serial, schedules

BASELINE = "cd373a24920d0684d78089c946cf4196a10f8261"
INITIAL = (0, 1)
MOVES = {"X": 1, "Y": -1}


def digest(path):
    return sha256(Path(path).read_bytes()).hexdigest()


def verify_theorems(lean):
    """Check local conservation and the distinguishing stale observation."""
    file = HERE / "Receipt.lean"
    output = subprocess.check_output([lean, file], timeout=20, text=True)
    assert all(word not in output for word in ("sorryAx", "unsafe", "error:")), output
    return {"version": subprocess.check_output([lean, "--version"], text=True).strip(),
            "tool_sha256": digest(lean), "source_sha256": digest(file),
            "axioms": output.strip().splitlines()}


def phase(client, workspace, old, version, balances, *, publish=True):
    """Publish an explicit pair of scalar balances under a new workspace version."""
    operations = [{"op": "set_version", "version": version, "expected_version": old[0] if old else None}]
    for label, value in zip(("a", "b"), balances, strict=True):
        goal = local(f"{label}_exact")
        name = local(label)
        operations.extend([
            {"op": "put_contract", "id": f"{label}_exact",
             "rules": [{"kind": "ensures", "predicate": f"result == {value}"}]},
            {"op": "put_function", "id": label, "signature": "() -> I64",
             "canonical_body": f"{{ return {value}; }}", "provided_contract": goal},
        ])
        interface = old[1][f"{label}_api"] if old else local(f"{label}_api")
        if not old:
            operations.extend([
                {"op": "put_contract", "id": f"{label}_public",
                 "rules": [{"kind": "ensures", "predicate": "0 <= result <= 5"}]},
                {"op": "put_interface", "id": f"{label}_api", "name": f"balance_{label}",
                 "public_contract": local(f"{label}_public")},
                {"op": "put_export", "interface": interface, "declaration":
                 {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_t51_{label}"}},
            ])
        operations.append({"op": "bind", "interface": interface, "implementation": name,
                           "expected_implementation": old[1][label] if old else None})
    edit = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                                                        f"publish-{version}", operations))
    verdict = client.call("verify_workspace", scope(edit))
    assert verdict["report"]["ok"] and verdict["report"]["report"]["status"] == "VERIFIED", verdict
    commit = client.call("commit_workspace", scope(edit)) if publish else None
    identities = dict(old[1]) | edit["identities"] if old else edit["identities"]
    return edit, commit, identities


def evaluate(client, snapshot):
    """Load independently named native balance exports from the exact snapshot."""
    artifact = client.call("build_package", {
        "snapshot_id": snapshot, "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": False,
    })
    library = ctypes.CDLL(artifact["artifact"])
    values = []
    for name in ("a", "b"):
        function = getattr(library, f"llmlang_c_t51_{name}")
        function.argtypes = ()
        function.restype = ctypes.c_int64
        values.append(function())
    return tuple(values)


def compare(executable, work):
    """Use two MCP clients, preserve refused state, then apply the oracle's fresh retry."""
    expected, serial_log = serial(INITIAL, MOVES, ("Y", "X"))
    assert serial_log == (("Y", "Posted", (1, 0), 1), ("X", "Posted", (0, 1), 2))
    stale = next((balances, log, trace) for balances, log, trace in schedules(INITIAL, MOVES, stale=True)
                 if [step[:2] for step in trace] == [("X", "Read"), ("Y", "Read"), ("Y", "Posted"), ("X", "Insufficient")])
    assert sum(stale[0]) == sum(expected) and stale[0] != expected

    with server(executable, work / "catalog") as first, server(executable, work / "catalog") as second:
        record = first.call("create_package", {"name": "t51_ledger_probe", "language_version": "2.5.8.1.1"})
        _, start_commit, old = phase(first, record, None, "1", INITIAL)
        reopened = first.call("open_workspace", {"snapshot_id": start_commit["snapshot_id"]})
        view = {"workspace_id": reopened["workspace_id"]}
        stale_request = scope(reopened)
        step, _, new = phase(second, reopened, ("1", old), "2", serial_log[0][2], publish=False)
        assert step["revision"] == stale_request["expected_revision"] + 1
        before = first.call("inspect_workspace", view)
        failed = first.call("commit_workspace", stale_request, succeeds=False)
        assert failed["code"] == "StaleRevision" and "verification" not in failed, failed
        after = first.call("inspect_workspace", view)
        assert after == before and after["revision"] == step["revision"], (before, after)
        rejected = first.call("verify_workspace", stale_request, succeeds=False)
        assert rejected["code"] == "StaleRevision", rejected
        step_commit = second.call("commit_workspace", scope(step))
        rebased = first.call("open_workspace", {"snapshot_id": step_commit["snapshot_id"]})
        _, end_commit, _ = phase(first, rebased, ("2", new), "3", expected)
    with server(executable, work / "fresh") as reader:
        history = []
        for commit, value in zip((start_commit, step_commit, end_commit), (INITIAL, serial_log[0][2], expected), strict=True):
            restored = reader.call("import_package", {"path": commit["package_path"]})
            assert restored["snapshot_id"] == commit["snapshot_id"]
            found = evaluate(reader, restored["snapshot_id"])
            assert found == value and sum(found) == 1
            history.append({"version": commit["version"], "revision": commit["revision"], "snapshot": restored["snapshot_id"], "balances": found})
    return {"oracle_serial": serial_log, "oracle_stale_mutant": stale, "stale_commit": failed,
            "candidate_revision_after_stale_request": after["revision"], "fresh_import_history": history}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda p: Path(p).resolve())
    parser.add_argument("lean", type=lambda p: Path(p).resolve())
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    args = parser.parse_args()
    with TemporaryDirectory(dir=args.scratch, prefix="llmlang-t51-") as path:
        try:
            results = compare(args.server, Path(path))
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "schema": "llmlang-t51-publication-qualification/1", "baseline": BASELINE,
        "python": platform.python_version(), "machine": platform.machine(), "kernel": platform.release(),
        "sources": {p.name: digest(p) for p in (Path(__file__), ROOT / "agent-test-tasks/t51_control.py")},
        "server_sha256": digest(args.server), "lean": verify_theorems(args.lean), "results": results,
    }, indent=2))


if __name__ == "__main__":
    main()
