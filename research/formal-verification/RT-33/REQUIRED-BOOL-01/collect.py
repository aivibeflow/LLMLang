"""Prospective source-bound Boolean replay capture. No solver substitution."""

import base64
import gzip
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[4]
SERVER = ROOT / "draft/build/server"
sys.path[:0] = [str(SERVER), str(SERVER/"tests")]
from mcp_client import connect_http
from mcp_test_daemon import daemon
from required_boolean_replay_target import PACKAGES, pins


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def main(sha, server, directory):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
    if git("rev-parse", "HEAD") != sha or git("status", "--porcelain"):
        raise ValueError("expected clean published checkout")
    out = Path(directory)
    out.mkdir()
    binary = sha256(Path(server).read_bytes())
    first, second = pins()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        seed = root/"seed"
        seed.mkdir(mode=0o700)
        setup = []
        with daemon(server, "--state-dir", seed, "--state-store", "json") as (url, token):
            with connect_http(url, token=token, timeout=240) as client:
                def setup_call(name, **args):
                    start = time.monotonic_ns()
                    reply = client.call_tool(name, args)
                    setup.append(dict(name=name, args=args, reply=reply, ns=time.monotonic_ns()-start))
                    (out/"setup.json").write_text(json.dumps(setup))
                    return reply["structuredContent"]
                for package in ("builtin","syscalls","darwin_io","stdlib"):
                    imported = setup_call("import_package", path=str(PACKAGES/package))
                ws = setup_call("open_workspace", snapshot_id=imported["snapshot_id"])
        seed_bytes = (seed/"state.json").read_bytes()
        (out/"seed.json.gz").write_bytes(gzip.compress(seed_bytes, mtime=0))
        for label in ("first", "zip", "run_id", "implementation_hash", "obligation_hash",
                      "query_digest", "stale", "damaged", "fallback"):
            home = root/label
            home.mkdir(mode=0o700)
            args = dict(workspace_id=ws["workspace_id"], expected_revision=ws["revision"])
            pin = dict(second if label == "zip" else first)
            if label in first:
                pin[label] = second[label]
            if label == "stale":
                args["expected_revision"] += 1
            if label != "fallback":
                args["required_boolean_replay"] = pin
            before = seed_bytes
            if label in ("damaged", "fallback"):
                state = json.loads(seed_bytes)
                table = state["workspaces"][ws["workspace_id"]]["program"]["tables"]["verification_runs"]
                cert = table[first["run_id"]]["certificate"]
                raw = base64.b64decode(cert["payload"])
                cert["payload"] = base64.b64encode(raw[:-1]+b"\xff").decode()
                before = json.dumps(state).encode()
            path = home/"state.json"
            path.write_bytes(before)
            row = dict(sha=sha, binary=binary, case=label, args=args, before=sha256(before))
            start = time.monotonic_ns()
            try:
                with daemon(server, "--state-dir", home, "--state-store", "json") as (url, token):
                    with connect_http(url, token=token, timeout=240) as client:
                        row["reply"] = client.call_tool("verify_workspace", args)
            except Exception as exc:
                row["failure"] = type(exc).__name__
            row.update(ns=time.monotonic_ns()-start, after=sha256(path.read_bytes()))
            with gzip.open(out/(label+".json.gz"), "xt") as stream:
                json.dump(row, stream)
    if sha256(Path(server).read_bytes()) != binary:
        raise ValueError("binary changed")


if __name__ == "__main__":
    main(*sys.argv[1:])
