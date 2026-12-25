"""Exercise the existing completion-view ABI separately from unified scalar calls."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from atomic_builtins import EDITION, publish
from unified_duplicates_e2e import session
from unified_size_spelling_e2e import apply


def function(name, signature, body):
    return {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
            "provided_contract": local("plain")}


def exposed(name, signature, body):
    return [
        function(name, signature, body),
        {"op": "put_interface", "id": name + "_api", "name": "waits." + name,
         "public_contract": local("plain")},
        {"op": "bind", "interface": local(name + "_api"), "implementation": local(name),
         "expected_implementation": None},
    ]


def exercise(server, work):
    with session(server, work) as client:
        builtin = publish(client.call, host_threads=True, key="waits-runtime")
        w = client.call("create_package", {"name": "waits", "language_version": EDITION})
        w = apply(client, w, "waits", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"],
             "expected_version": None},
            *exposed("observe", "async (peer: TaskCancelRef) -> I64", """{
                let view = match builtin::task_completion(peer) {
                    Some(view) => view,
                    None => return -1i64,
                };
                if builtin::task_completion_wait_for(&view, 0u32).await { return -2i64; }
                builtin::task_completion_wait(&view).await;
                if !builtin::task_completion_is_ready(&view) { return -3i64; }
                if !builtin::task_completion_wait_for(&view, 0u32).await { return -4i64; }
                if !builtin::task_completion_wait_yield_for(&view, 0u32).await { return -5i64; }
                23i64
            }"""),
            *exposed("producer", "async () -> I64", "{ builtin::task_yield().await; 19i64 }"),
            *exposed("cancel_waiter", "async (waiter: TaskCancelRef) -> I64", """{
                let view = match builtin::task_completion(waiter) {
                    Some(view) => view,
                    None => return -1i64,
                };
                if !builtin::task_cancel(waiter) { return -2i64; }
                builtin::task_completion_wait(&view).await;
                if !builtin::task_completion_is_ready(&view) { return -3i64; }
                31i64
            }"""),
            *exposed("main", "() -> ExitStatus", """{
                let waiter = builtin::task_cancel_new();
                let canceller = builtin::task_cancel_new();
                match builtin::task_run_cancellable_pair_i64(
                    &waiter, waits::observe(&canceller), &canceller, waits::cancel_waiter(&waiter)) {
                    Some(outcome) => match (outcome.first, outcome.second) {
                        (None, Some(31)) => (),
                        _ => return 3,
                    },
                    None => return 4,
                }
                let first = builtin::task_cancel_new();
                let second = builtin::task_cancel_new();
                let cold = waits::producer();
                let moved = cold;
                let observer = waits::observe(&second);
                match builtin::task_run_cancellable_pair_i64(
                    &first, observer, &second, moved) {
                    Some(pair) => match (pair.first, pair.second) {
                        (Some(23), Some(19)) => 0,
                        _ => 1,
                    },
                    None => 2,
                }
            }"""),
        ])
        plain = w["identities"]["plain"]
        refusals = {}
        for label, signature, body, reason in [
            ("borrow", "(view: TaskCompletionRef) -> TaskCompletionRef", "{ view }",
             "task completion view borrows are parameter types"),
            ("block", "async (view: TaskCompletionRef) -> I64",
             "{ builtin::task_completion_block_for(view, 0u32); 0i64 }", "can block"),
            ("fiber", "(view: TaskCompletionRef) -> I64 effects(suspends)",
             "{ builtin::task_completion_block_for(view, 0u32); 0i64 }", "can block"),
        ]:
            rejected = apply(client, w, label, [dict(function(label, signature, body), provided_contract=plain)],
                             succeeds=False)
            assert reason in rejected["message"], rejected
            refusals[label] = rejected["message"]
        for kind, signature in [
            ("async", "async (view: TaskCompletionRef) -> I64"),
            ("stackful", "(view: TaskCompletionRef) -> I64 effects(suspends)"),
        ]:
            helpers = [
                *exposed("park", "(view: TaskCompletionRef) -> I64",
                         "{ builtin::task_completion_block_for(view, 0u32); 1i64 }"),
                *exposed("forward", "(view: TaskCompletionRef) -> I64", "{ waits::park(view) }"),
                function("hidden", signature, "{ waits::forward(view) }"),
            ]
            for op in helpers:
                for field in ("provided_contract", "public_contract"):
                    if field in op:
                        op[field] = plain
            error = apply(client, w, "indirect-" + kind, helpers, succeeds=False)
            assert "thread_block" in error["message"], error
            assert "waits::forward -> waits::park -> builtin::task_completion_block_for" in error["message"]
            refusals[kind] = error["message"]
        verified = client.call("verify_workspace", scope(w))
        report = verified["report"]["report"]
        assert verified["report"]["ok"]
        tasks = {r["primitive"]: r for r in report["primitive_boundaries"]}
        assert report["status"] == "ASSUMPTIONS_RECORDED"
        assert all(row["calls"] and row["status"] == "ASSUMED" for row in tasks.values())
        for wait in ("wait", "wait_for", "wait_yield_for"):
            row = tasks["builtin__task_completion_" + wait]
            assert row["primitive_contract"]["blocks_current_thread"] is False, row
        assert len(tasks) == 9
        print(report["status"], sorted(tasks), flush=True)
        committed = client.call("commit_workspace", scope(w))
    with session(server, work) as client:
        built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
                                               "optimize": False})
        subprocess.run([built["artifact"]], check=True, timeout=10)
        print(builtin["snapshot_id"], committed["snapshot_id"], built["verification_status"])
        return {"runtime": builtin["snapshot_id"], "application": committed["snapshot_id"],
                "task_boundaries": tasks, "status": report["status"], "refusals": refusals,
                "build": built, "exit_status": 0}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = exercise(args.server.resolve(strict=True), Path(tmp))
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
