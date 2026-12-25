"""Exercise the hosted activation ABI across a cold file-store restart."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import server
from atomic_builtins import publish
from libc_fixtures import publish_scoped_errno
from local_tasks_target import check_scoped_movable_join_source
from pinned_fiber_target import author


def exercise(binary, work):
    receipts = check_scoped_movable_join_source(binary, work / "receipts")
    evidence = {}
    state = work / "activation"
    with server(binary, state, state_store="file") as client:
        builtin = publish(client.call, pinned_fiber=True, libc=True, movable_scope=True,
                          stackful_timer=True, mixed_movable_fiber=True)
        libc = publish_scoped_errno(client.call, builtin)
        app = author(client, builtin, libc, evidence_out=evidence)
        assert evidence["status"] == "PARTIALLY_VERIFIED"
        assert all(p["status"] == "ASSUMED" for p in evidence["primitive_boundaries"])
        tasks = {p["primitive"]: p for p in evidence["primitive_boundaries"]}
        for name in ("task_fiber_wait_completion_for", "task_take_movable_result_i64",
                     "task_movable_child_completion", "task_cancel_movable_child_i64"):
            boundary = tasks["builtin__" + name]
            assert boundary["status"] == "ASSUMED" and boundary["calls"]
            assert boundary["primitive_contract"]["blocks_current_thread"] is False
        for name in ("task_run_movable_scope_i64", "task_run_fiber_pair_i64",
                     "task_run_cancellable_fiber_pair_i64"):
            assert tasks["builtin__" + name]["primitive_contract"]["blocks_current_thread"] is True
    with server(binary, state, state_store="file") as client:
        built = client.call("build_package", {"snapshot_id": app["snapshot_id"],
                                             "target": "linux-x86_64", "optimize": False})
        subprocess.run([built["artifact"]], timeout=15, check=True)
    print(app["snapshot_id"], evidence["status"], len(evidence["primitive_boundaries"]), built["verification_status"])
    return {"receipts": receipts, "runtime": builtin["snapshot_id"], "libc": libc["snapshot_id"],
            "application": app["snapshot_id"], "report": evidence, "build": built, "exit_status": 0}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = exercise(args.server.resolve(strict=True), Path(tmp))
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
