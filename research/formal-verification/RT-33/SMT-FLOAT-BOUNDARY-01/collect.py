"""Run from repository root. No daemon, cache or workspace survives a run."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import secrets
import shlex
import shutil
import sys
from tempfile import TemporaryDirectory
from threading import Event
from time import monotonic_ns
from unittest.mock import patch
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "SMT-TYPED-CANCEL-NOTICE-01"
helpers = runpy.run_path(str(PRIOR / "check.py"))
send = helpers["send"]
sys.path.insert(0, "draft/build/server/tests")
from mcp_e2e import apply_request, local, scope, server, stop_suite_daemon

matched = "--matched" in sys.argv
token = secrets.token_urlsafe(32)
launch = runpy.run_path(str(HERE.parent / "F32-VERIFIER-CATALOG-RESTART-01/check.py"))["matched_daemon"]
binary = Path("draft/build/server/target/debug/llmlang-server").resolve()
solver = Path(shutil.which(os.environ.get("Z3", "z3"))).resolve()
extras = dict(capabilities=["smtlib"], evidence="checked-proof", timeout_ms=0,
              cancellation_token="cancelled", smtlib="(check-sat-assuming (p))")
data = {"sha256": {p.name: sha256(p.read_bytes()).hexdigest()
                   for p in (binary, solver, PRIOR / "backend.py")}, "cases": {}}


def start(stack, base, label, kind, shared):
    home = base / label
    state = home / "state"
    state.mkdir(parents=True)
    if shared:
        (state / "proof-cache").symlink_to(shared)
    if label not in ("heldA", "timeoutA"):
        (home / "release").touch()
    env = dict(Z3=str(wrapper), LLMLANG_NOTICE_TEST=str(home), LLMLANG_NOTICE_Z3=str(solver))

    with patch.dict(os.environ, env):
        if matched:
            os.environ.pop("LLMLANG_NOTICE_TEST")
            client, pid = stack.enter_context(launch(binary, state, "sqlite", token))
            (root / str(pid)).symlink_to(home)
        else:
            stack.callback(stop_suite_daemon, state)
            client = stack.enter_context(server(binary, state, state_store="sqlite"))
    stack.callback((home / "release").touch)
    if "tools" not in data:
        data["init"] = client.client.server
        data["tools"] = {x["name"]: x["inputSchema"] for x in client.request("tools/list")["tools"]}
    work = client.call("create_package", {"name": "timeout_resume", "language_version": "1.5.7.0.0"})
    rhs = "bits(value)" if label.endswith("A") else "0"
    edit = apply_request(work["workspace_id"], 0, "init", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "exact", "rules": [
            {"kind": "ensures", "predicate": "bits(result) == " + rhs}]},
        {"op": "put_function", "id": "identity", "signature": f"(value: {kind}) -> {kind}",
         "canonical_body": "{ value }", "provided_contract": local("exact")},
        {"op": "put_interface", "id": "api", "name": "identity", "public_contract": local("exact")},
        {"op": "bind", "interface": local("api"), "implementation": local("identity"),
         "expected_implementation": None}])
    edited = client.call("apply_change_set", edit)
    transport = client.client._transport
    route = urlsplit(transport._url), dict(transport._headers)
    row = {"edit": edit, "edited": edited, "calls": []}
    data["cases"][kind][label] = row

    def call(tool="verify_workspace", **fields):
        args = scope(edited) | fields
        msg = {"method": "tools/call", "id": 700 + len(row["calls"]),
               "params": {"name": tool, "arguments": args}}
        log = home / "commands"
        offset = log.stat().st_size if log.exists() else 0
        begin = monotonic_ns()
        reply = send(route, msg)
        end = monotonic_ns()
        wire = [json.loads(line) for line in log.read_bytes()[offset:].splitlines()] if log.exists() else []
        row["calls"].append(dict(request=msg, reply=reply, wire=wire, begin=begin, end=end,
                                 cache=sorted(p.name for p in (state / "proof-cache").glob("*"))))
    return call, route, row


def run(base, kind):
    shared = base / "shared"
    shared.mkdir(parents=True)
    data["cases"][kind] = {}
    with ExitStack() as stack, ThreadPoolExecutor(2) as pool:
        for label in ("freshA", "freshB"):
            call, _, _ = start(stack, base, label, kind, None)
            call()
        held, route, row = start(stack, base, "heldA", kind, shared)
        duplicate, _, _ = start(stack, base, "duplicateA", kind, shared)
        wrong, _, _ = start(stack, base, "sharedB", kind, shared)
        pending = pool.submit(held)
        try:
            row["decision"] = helpers["gate_file"](base / "heldA/held")
            notice = {"method": "notifications/cancelled", "params": {"requestId": 700}}
            sent = Event()
            ack = pool.submit(send, route, notice, sent)
            assert sent.wait(2)
            row["sent"] = monotonic_ns()
            duplicate()
            wrong()
            row["pending"] = not pending.done()
            row["release"] = monotonic_ns()
        finally:
            (base / "heldA/release").touch()
        pending.result()
        row["notice"] = [notice, ack.result()]
        held()
        if matched:
            reader, _, _ = start(stack, base, "readerA", kind, shared)
            reader()
        for tool in ("verify_workspace", "commit_workspace"):
            held(tool, expected_revision=0)
            for key, value in extras.items():
                wrong(tool, **{key: value})
            if matched:
                for option in (True, False, "false"):
                    wrong(tool, run_process_cases=option)
        if kind == "F32":
            timeout, _, _ = start(stack, base, "timeoutA", kind, None)
            timeout()
            timeout()


with TemporaryDirectory() as scratch:
    root = Path(scratch)
    wrapper = root / "z3"
    wrapper.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(PRIOR / "backend.py")]) + ' "$@"\n')
    if matched:
        wrapper.write_text(wrapper.read_text().replace("exec ", 'export LLMLANG_NOTICE_TEST="$(dirname "$0")/$PPID"\nexec '))
    wrapper.chmod(0o700)
    for kind in ("F8E4M3FN", "F8E5M2", "F16", "F32", "F64"):
        print(kind, file=sys.stderr)
        try:
            run(root / kind, kind)
        finally:
            Path(sys.argv[1]).write_text(json.dumps(data, sort_keys=True) + "\n")
