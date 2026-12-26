"""Exercise the existing completion-view ABI separately from unified scalar calls."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from host_threads_target import (
    PUBLICATION_BODY, PUBLICATION_NAME, PUBLICATION_PACKAGE, author_atomic_probe, build_start_fault,
    check_native_atomic_outcomes,
)
from mcp_e2e import local, scope
from unified_stdlib_byte_sequence_e2e import clean_git_package
from atomic_builtins import EDITION, hosted_thread_wrappers, publish, wrappers
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, public_function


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


def exercise(server, work, store="file"):
    with session(server, work / "author", store) as client:
        builtin = publish(client.call, host_threads=True, key="waits-runtime")
        w = client.call("create_package", {"name": "waits", "language_version": EDITION})
        operations = [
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
        ]
        w = apply(client, w, "waits", operations)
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
        assert builtin["version"] == "1.2"
        # Attempt the live source forms verbatim through the unified frontend
        # before reporting which portions still require the hosted ABI.
        candidate = create(client, "hosted_candidates")
        blocked = {}
        sources = [op for op in operations if op["op"] == "put_function"]
        sources.append(function("probe", "() -> I64", PUBLICATION_BODY))
        for op in sources:
            error = apply(client, candidate, op["id"], [
                {"op": "put_contract", "id": "plain", "rules": []}, op,
            ], succeeds=False)
            blocked[op["id"]] = error
        assert client.call("inspect_workspace", {"workspace_id": candidate["workspace_id"]})["revision"] == 0
        scheduling = verified["scheduling_projection"]
        rows, ids = scheduling["functions"], w["identities"]
        for name, mask in [("observe", 6), ("cancel_waiter", 6), ("producer", 2)]:
            row = rows[ids[name]]
            assert row["known_may_mask"] == mask and row["unknown_mask"] == 9
            assert row["forbids"]["thread_block"]["status"] == "satisfied"
        driver = rows[ids["main"]]
        assert driver["known_may_mask"] == 16 and not driver["inline"]
        assert {pin for _, pin in driver["submitted"]} == {ids[k] for k in ("observe", "producer", "cancel_waiter")}
        for task in tasks.values():
            assert task["primitive_runtime_digest"] and task["primitive_contract_hash"]
            for edge in task["calls"]:
                assert edge["callee_impl_hash"] == task["implementation_hash"]
                assert edge["caller_required_contract_hash"] == task["contract_hash"]
                assert edge["verification_context_hash"] and edge["obligation_hash"]
        relaxed = PUBLICATION_BODY.replace("Acquire", "Relaxed").replace("Release", "Relaxed")
        bad = author_atomic_probe(client, builtin, "relaxed_flag", relaxed)
        failed = client.call("verify_workspace", scope(bad))["report"]
        assert not failed["ok"] and 2 in failed["report"]["concurrency_checks"][0]["possible_results"], failed
        assert client.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"

    # Check the exact Linux provider bodies separately, without relying on
    # consumer failures in a workspace with no retained package requirements.
    with session(server, work / "providers", store) as client:
        candidate = create(client, "builtin")
        used = {name.removeprefix("builtin__") for name in tasks}
        used.update(("atomic_new_i64", "atomic_load_i64", "atomic_store_i64", "thread_run_scoped_i64"))
        providers = {}
        for name, signature, body in [*hosted_thread_wrappers(), *wrappers()]:
            if name not in used:
                continue
            operations = public_function("builtin", name, signature, body)
            for operation in (operations[0], operations[2]):
                operation.update(arch="x86_64", os="linux")
            providers[name] = apply(client, candidate, name, [
                {"op": "put_contract", "id": "plain", "rules": []}, *operations,
            ], succeeds=False)
        assert set(providers) == used
        assert client.call("inspect_workspace", {"workspace_id": candidate["workspace_id"]})["revision"] == 0

    original = json.loads((PUBLICATION_PACKAGE / "package.json").read_text())
    roots = [("builtin", builtin), ("waits", committed),
             (PUBLICATION_NAME, {**original, "package_path": str(PUBLICATION_PACKAGE)})]
    checkouts = {name: clean_git_package(work / name, dict(row, package_name=name)) for name, row in roots}
    # The v15 runtime snapshot also covers timestamped verification history.
    # Compare selected definitions and obligations independently of run times.
    definitions = {name: sha256((checkouts["builtin"] / (name + ".dump")).read_bytes()).hexdigest()
                   for name in ("functions", "function_signatures", "interfaces", "bindings",
                                "contracts", "contract_rules", "verification_obligations")}
    with session(server, work / "clean", store) as client:
        missing = client.call("import_package", {"path": str(checkouts["waits"])}, succeeds=False)
        assert "builtin" in missing["message"], missing
        for name, row in roots:
            imported = client.call("import_package", {"path": str(checkouts[name])})
            assert imported["snapshot_id"] == row["snapshot_id"]
    with session(server, work / "clean", store) as client:
        restored = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
        replay = client.call("verify_workspace", scope(restored))
        assert replay["scheduling_projection"] == scheduling
        assert replay["report"]["report"]["primitive_boundaries"] == report["primitive_boundaries"]
        atomic = client.call("open_workspace", {"snapshot_id": original["snapshot_id"]})
        checks = client.call("verify_workspace", scope(atomic))["report"]["report"]["concurrency_checks"]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}
        for row in checks:
            assert row["model"] == "llmlang.adr-052.bounded.v1" and row["status"] == "VERIFIED"
            assert row["possible_results"] == [-1, 0, 1, 3]
            assert len(row["primitive_assumptions"]) == 4
            assert all(p["contract_hash"] and p["runtime_digest"] for p in row["primitive_assumptions"])
        check_native_atomic_outcomes(client, work, os.environ.get("RUSTC", "rustc"), build_start_fault(work),
                                     original, PUBLICATION_NAME + ".probe", [0, 1, 3])
        for optimize in (False, True):
            built = client.call("build_package", {"snapshot_id": committed["snapshot_id"],
                                "target": "linux-x86_64", "optimize": optimize})
            assert built["verification_status"] == "unchecked"
            subprocess.run([built["artifact"]], check=True, timeout=10)
        print(store, builtin["snapshot_id"], committed["snapshot_id"], built["verification_status"], flush=True)
        return {"providers": providers, "blocked": blocked, "definitions": definitions, "runtime": builtin["snapshot_id"], "application": committed["snapshot_id"],
                "task_boundaries": tasks, "status": report["status"], "refusals": refusals,
                "scheduling": scheduling, "atomic": checks, "missing": missing, "build": built, "exit_status": 0}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = {store: exercise(args.server.resolve(strict=True), Path(tmp) / store, store)
                  for store in ("file", "sqlite")}
        for key in ("providers", "blocked", "definitions", "application", "task_boundaries", "scheduling", "refusals", "atomic"):
            assert result["file"][key] == result["sqlite"][key], key
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
