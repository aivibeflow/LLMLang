"""Focused repro of the concurrency-verification hang.

Replays the check_ordered_fetch_add fixture loop (author, verify, repeated
verify, commit, witness author, failing witness commit) against one server
until a call stops returning. Prints the instrumentation trail.
"""

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

SUPPORTED_VERSIONS = ("2025-06-18", "2024-11-05", "2025-03-26")

SOURCE = """{
    let payload = builtin::atomic_new_i64(0i64);
    let flag = builtin::atomic_new_i64(0i64);
    match builtin::thread_run_scoped_i64(|| {
        let ready = builtin::atomic_load_i64(&flag, Acquire);
        let data = builtin::atomic_load_i64(&payload, Relaxed);
        2i64 * ready + data
    }, || {
        builtin::atomic_store_i64(&payload, 1i64, Relaxed);
        builtin::atomic_store_i64(&flag, 1i64, Release);
    }) {
        Ok(value) => value,
        Err(_) => -1i64,
    }
}"""

RELAXED = SOURCE.replace("Acquire", "Relaxed").replace("Release", "Relaxed")

EDITION = "2.5.8.1.1"


def author_operations(label, body, predicate, builtin_version):
    return [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "builtin", "version": builtin_version,
         "expected_version": None},
        {"op": "put_contract", "id": "guarantee",
         "rules": [{"kind": "ensures", "predicate": predicate}]},
        {"op": "put_function", "id": "probe", "signature": "() -> I64",
         "canonical_body": body, "provided_contract": {"local": "guarantee"}},
        {"op": "put_interface", "id": "probe_api", "name": "probe",
         "public_contract": {"local": "guarantee"}},
        {"op": "bind", "interface": {"local": "probe_api"},
         "implementation": {"local": "probe"}, "expected_implementation": None},
    ]


def publish_builtins(send, read, name):
    """Publish a minimal builtin package with the primitives the body uses."""
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
    ]
    primitives = {
        "builtin__atomic_new_i64": "(value: I64) -> Atomic<I64>",
        "builtin__atomic_load_i64": "(cell: AtomicRef<I64>, order: AtomicOrder) -> I64",
        "builtin__atomic_store_i64":
            "(cell: AtomicRef<I64>, value: I64, order: AtomicOrder) -> Unit",
        "builtin__thread_run_scoped_i64":
            "(entry: ThreadEntryI64, parent: ParentCallback) -> Result<I64, ThreadScopeError>",
    }
    for primitive, signature in primitives.items():
        short = primitive.removeprefix("builtin__")
        operations.extend([
            {"op": "put_function", "id": short, "signature": signature,
             "canonical_body": "external", "provided_contract": "plain",
             "arch": "x86_64", "os": "linux"},
        ])
    return None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--server", required=True)
    parser.add_argument("--state-dir", required=True)
    parser.add_argument("--python", default="/nonexistent/unavailable-python")
    parser.add_argument("--builtin-version", required=True,
                        help="published builtin version to pin (from atomic_builtins.publish)")
    parser.add_argument("--cycles", type=int, default=6)
    parser.add_argument("--timeout", type=float, default=240.0)
    args = parser.parse_args()

    process = subprocess.Popen(
        [args.server, "--state-dir", args.state_dir, "--python", args.python],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=None, bufsize=0,
    )
    print(f"server pid={process.pid}", flush=True)
    stream_in, stream_out = process.stdin, process.stdout

    def send(message):
        stream_in.write((json.dumps(message) + "\n").encode())
        stream_in.flush()

    def read(timeout):
        deadline = time.monotonic() + timeout
        line = stream_out.readline()
        if not line:
            raise EOFError("server closed stdout")
        return json.loads(line)

    def call(name, arguments, timeout):
        request_id = next(call.counter)
        call.counter = itertools.count(request_id + 1)
        started = time.monotonic()
        send({"jsonrpc": "2.0", "id": request_id, "method": "tools/call",
              "params": {"name": name, "arguments": arguments}})
        reply = read(timeout)
        elapsed = time.monotonic() - started
        result = reply.get("result", {})
        error = result.get("isError", False)
        print(f"[repro] {name} {elapsed:.2f}s error={error}", flush=True)
        return result, elapsed

    call.counter = itertools.count(3)

    send({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": SUPPORTED_VERSIONS[0], "capabilities": {},
        "clientInfo": {"name": "repro", "version": "1.0"}}})
    read(args.timeout)
    send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    for cycle in range(args.cycles):
        label = f"concurrent_repro_{cycle}"
        print(f"=== cycle {cycle} ===", flush=True)
        created, _ = call("create_package",
                          {"name": label, "language_version": EDITION}, args.timeout)
        workspace_id = created["structuredContent"]["workspace_id"]
        applied, _ = call("apply_change_set", {
            "workspace_id": workspace_id, "expected_revision": 0,
            "idempotency_key": label, "operations": author_operations(
                label, SOURCE, "result == -1 or (result >= 0 and result != 2)",
                args.builtin_version)}, args.timeout)
        revision = applied["structuredContent"]["revision"]
        scope = {"workspace_id": workspace_id, "expected_revision": revision}
        call("verify_workspace", scope, args.timeout)
        call("verify_workspace", scope, args.timeout)
        call("commit_workspace", scope, args.timeout)
        witness = f"{label}_witness"
        created_w, _ = call("create_package",
                            {"name": witness, "language_version": EDITION}, args.timeout)
        witness_id = created_w["structuredContent"]["workspace_id"]
        applied_w, _ = call("apply_change_set", {
            "workspace_id": witness_id, "expected_revision": 0,
            "idempotency_key": witness, "operations": author_operations(
                witness, RELAXED, "result != 2", args.builtin_version)}, args.timeout)
        revision_w = applied_w["structuredContent"]["revision"]
        call("commit_workspace",
             {"workspace_id": witness_id, "expected_revision": revision_w}, args.timeout)
    print("REPRO-COMPLETED", flush=True)
    process.stdin.close()
    process.wait(timeout=30)


if __name__ == "__main__":
    import itertools
    main()
