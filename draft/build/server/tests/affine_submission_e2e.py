"""Resolve hosted task submissions through MCP, then replay after File and SQLite restarts."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from atomic_builtins import publish
from blocking_offload_target import check_submitted_callback_blocking
from mcp_e2e import scope
from unified_duplicates_e2e import session


def exercise(binary, state, store):
    with session(binary, state, store) as client:
        runtime = publish(client.call, host_threads=True, blocking_offload=True, pinned_fiber=True,
                          movable_scope=True, mixed_movable_fiber=True)
        app, report, refusals = check_submitted_callback_blocking(client, runtime, extended=True)
        assert len(refusals) == 38, refusals.keys()
    with session(binary, state, store) as client:
        reopened = client.call("open_workspace", {"snapshot_id": app["snapshot_id"]})
        replay = client.call("verify_workspace", scope(reopened))["report"]
        assert replay["ok"] and replay["report"]["primitive_boundaries"] == report["primitive_boundaries"]
        request = {"snapshot_id": app["snapshot_id"], "target": "linux-x86_64", "optimize": False}
        for optimize in (False, True):
            built = client.call("build_package", {**request, "optimize": optimize})
            assert built["snapshot_id"] == app["snapshot_id"] and built["target"] == request["target"]
            assert built["verification_status"] == "unchecked"
            subprocess.run([built["artifact"]], timeout=15, check=True)
        wrong = client.call("build_package", {**request, "target": "linux-i686"}, succeeds=False)
        assert wrong["code"] == "UnsupportedProfile", wrong
    print(app["snapshot_id"], report["status"], len(report["primitive_boundaries"]), built["verification_status"])
    return {"runtime": runtime["snapshot_id"], "application": app["snapshot_id"], "report": report,
            "build": built, "refusals": refusals, "wrong_target": wrong, "exit_status": 0}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = {store: exercise(args.server.resolve(strict=True), Path(tmp) / store, store)
                  for store in ("file", "sqlite")}
        for field in ("application", "report", "refusals"):
            assert result["file"][field] == result["sqlite"][field], field
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
