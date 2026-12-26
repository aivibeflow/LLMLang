"""One clean-daemon capture. The collector never imports the audit."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from inputs import ROOT, cases

server = ROOT / "draft/build/server"
sys.path[:0] = [str(server), str(server/"tests")]
from mcp_client import connect_http
from mcp_test_daemon import daemon


def main(sha, binary):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
    if git("rev-parse", "HEAD") != sha or git("status", "--porcelain"):
        raise ValueError("expected clean published checkout")
    digest = hashlib.sha256(Path(binary).read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory() as state, daemon(binary, "--state-dir", state) as endpoint:
        url, token = endpoint
        with connect_http(url, token=token, timeout=10) as client:
            def call(case, route, request, tool="boolean_session"):
                before = time.monotonic_ns()
                row = dict(sha=sha, binary=digest, case=case, route=route,
                           name=tool, arguments=request)
                try:
                    response = client.call_tool(tool, request)
                    row["reply"] = response
                    return response.get("structuredContent", {})
                except Exception as exc:
                    row["exception"] = type(exc).__name__
                    raise
                finally:
                    row["ns"] = time.monotonic_ns()-before
                    print(json.dumps(row), flush=True)

            call("probe", "setup", {"action": "capabilities"})
            workspace = call("create", "setup", {"name": "session", "language_version": "2.5.8.1.1"},
                             "create_package")
            pin = {"workspace_id": workspace["workspace_id"]}
            call("before", "setup", pin, "inspect_workspace")
            for name, route, _, request in cases():
                result = call(name, route, request)
                for _ in range(32):
                    if result.get("status") != "pending":
                        break
                    cursor = result["cursor"]
                    action = "cancel" if name == "cancel" else "resume"
                    result = call(name, route, dict(action=action, cursor=cursor))
                    if action == "cancel":
                        call(name, route, dict(action="resume", cursor=cursor))
                        break
            call("after", "setup", pin, "inspect_workspace")
    if hashlib.sha256(Path(binary).read_bytes()).hexdigest() != digest:
        raise ValueError("binary changed")


if __name__ == "__main__":
    main(*sys.argv[1:])
