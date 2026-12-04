"""Replay the single hanging verify_workspace call against a preserved state.

Usage:
  python3 mcp_replay.py --state-dir DIR [--fifo-dir DIR] [--workspace ID] [--revision N]

With --fifo-dir the server is expected to run externally (e.g. under gdb) with
its stdin/stdout attached to <fifo-dir>/in and <fifo-dir>/out. Without it the
server binary is spawned directly.
"""

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

SUPPORTED_VERSIONS = ("2025-06-18", "2024-11-05", "2025-03-26")


def read_message(stream, deadline):
    while True:
        line = stream.readline()
        if line:
            return json.loads(line)
        if line == b"":
            raise EOFError("server closed stdout")
        if time.monotonic() > deadline:
            raise TimeoutError("no response")
        time.sleep(0.01)


def send(stream, message):
    stream.write((json.dumps(message) + "\n").encode())
    stream.flush()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--server", default="draft/build/server/target/debug/llmlang-server")
    parser.add_argument("--state-dir", required=True)
    parser.add_argument("--python", default="/nonexistent/unavailable-python")
    parser.add_argument("--fifo-dir")
    parser.add_argument("--workspace", default="workspace-57")
    parser.add_argument("--revision", type=int, default=1)
    parser.add_argument("--call", default="verify_workspace",
                        choices=("verify_workspace", "commit_workspace", "create_package"))
    parser.add_argument("--name", default="replay_probe")
    parser.add_argument("--language-version", default="2.5.8.1.1")
    parser.add_argument("--timeout", type=float, default=120.0)
    args = parser.parse_args()

    if args.fifo_dir:
        fifo_in = open(Path(args.fifo_dir) / "in", "wb", buffering=0)
        fifo_out = open(Path(args.fifo_dir) / "out", "rb", buffering=0)
    else:
        process = subprocess.Popen(
            [args.server, "--state-dir", args.state_dir, "--python", args.python],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0,
        )
        fifo_in, fifo_out = process.stdin, process.stdout
        print(f"server pid={process.pid}", flush=True)

    deadline = time.monotonic() + args.timeout
    send(fifo_in, {
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocolVersion": SUPPORTED_VERSIONS[0], "capabilities": {},
            "clientInfo": {"name": "llmlang-replay", "version": "1.0.0"},
        },
    })
    reply = read_message(fifo_out, deadline)
    print("initialize:", json.dumps(reply)[:200], flush=True)
    send(fifo_in, {"jsonrpc": "2.0", "method": "notifications/initialized"})
    started = time.monotonic()
    arguments = (
        {"name": args.name, "language_version": args.language_version}
        if args.call == "create_package"
        else {"workspace_id": args.workspace, "expected_revision": args.revision}
    )
    send(fifo_in, {
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": args.call, "arguments": arguments},
    })
    try:
        reply = read_message(fifo_out, deadline)
        print(f"{args.call} returned after {time.monotonic() - started:.2f}s:")
        text = json.dumps(reply)
        print(text[:2000], flush=True)
        print("DONE-RETURNED")
    except TimeoutError:
        print(f"verify_workspace TIMED OUT after {time.monotonic() - started:.2f}s")
        print("DONE-HUNG")
    fifo_in.close()


if __name__ == "__main__":
    main()
