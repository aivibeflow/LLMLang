"""Record live MCP exchanges and client cancellation boundaries, once."""

import gzip
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from boolean_replay_target import PACKAGES, SOURCE, TYPED, Subject, connect_http, daemon, verify_replay


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


def main(sha, executable, output):
    if git("rev-parse", "HEAD") != sha or git("status", "--porcelain"):
        raise ValueError("use the clean published revision")
    if hashlib.sha256(SOURCE.read_bytes()).hexdigest() != "d9e0b47162bee2e37cfec9d969ce460116429bc348b7ad83d0d392bcbbd71044":
        raise ValueError("unexpected source")
    subjects = json.loads(SOURCE.read_bytes())["subjects"]
    with gzip.open(output, "xt") as log:
        def record(**event):
            print(json.dumps(event, separators=(",", ":")), file=log, flush=True)

        record(commit=sha, tree=git("rev-parse", "HEAD^{tree}"),
               binary=hashlib.sha256(Path(executable).read_bytes()).hexdigest())
        with tempfile.TemporaryDirectory() as state, daemon(executable, "--state-dir", state) as (url, token):
            with connect_http(url, token=token, timeout=240) as client:
                request = client.request

                def capture(method, **params):
                    start = time.monotonic_ns()
                    response = request(method, **params)
                    record(method=method, params=params, response=response, ns=time.monotonic_ns()-start)
                    return response

                client.request = capture
                for package in ("builtin", "syscalls", "darwin_io", "stdlib"):
                    reply = client.call_tool("import_package", dict(path=str(PACKAGES/package)))
                ws = client.call_tool("open_workspace", dict(
                    snapshot_id=reply["structuredContent"]["snapshot_id"]))["structuredContent"]
                for name in ("first", "zip"):
                    data = subjects[name].copy()
                    data.pop("payload")
                    wire = data.pop("wire")
                    subject = Subject(**data.pop("manifest"), **data)
                    count = 1 << len(TYPED[name].names)
                    for route in ("typed", "wire"):
                        for case in ("exact", "short", "cancel", "stale"):
                            record(name=name, route=route, case=case)
                            calls = 0

                            def stop():
                                nonlocal calls
                                calls += 1
                                return case == "cancel" and calls == 4

                            start = time.monotonic_ns()
                            result = verify_replay(
                                client, ws["workspace_id"], ws["revision"] + int(case == "stale"),
                                subject, wire, query=TYPED[name] if route == "typed" else None,
                                rows=count-int(case == "short"), cancelled=stop)
                            record(result=result, polls=calls, ns=time.monotonic_ns()-start)


if __name__ == "__main__":
    main(*sys.argv[1:])
