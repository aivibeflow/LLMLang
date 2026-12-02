"""Publish, import and build a stackless handoff across two Linux workers."""

from pathlib import Path
import subprocess

from atomic_builtins import EDITION, publish
from c_import_target import binding, declaration, file_digest, make_archive
from local_tasks_target import bind, function
from mcp_e2e import apply_request, scope, server
from run_timing import step


def check_stackless_handoff(executable, root, python):
    source = Path(__file__).with_name("fixtures") / "stackless_handoff.c"
    with step("command", "compile-stackless-handoff-c"):
        archive = make_archive(root, "stackless_handoff", source.read_text(), "-O2")
    with server(executable, root / "handoff-author", python) as client:
        builtin = publish(client.call, host_threads=True, libc=True, stackless_handoff=True)
        workspace = client.call("create_package", {"name": "handoff", "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "handoff", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            declaration("worker_id_c", "handoff_worker_id", archive), *binding("worker_id_c", target=True),
            declaration("tls_exchange_c", "handoff_tls_exchange", archive), *binding("tls_exchange_c", target=True),
            function("worker_id", "() -> I32", "{ handoff::worker_id_c(0i32) }"), *bind("worker_id"),
            function("tls_exchange", "(value: I32) -> I32", "{ handoff::tls_exchange_c(value) }"),
            *bind("tls_exchange"),
            function("move_once", "async (source: I32) -> I64", """{
                if handoff::worker_id() != source || builtin::libc_errno_get() != 0i32 { return -1i64; }
                if handoff::tls_exchange(17i32) != 17i32 { return -2i64; }
                builtin::libc_errno_set(91i32);
                if !builtin::task_switch_worker().await { return -3i64; }
                let destination = handoff::worker_id();
                if destination == source || destination <= 0i32 { return -4i64; }
                if handoff::tls_exchange(44i32) != 0i32 { return -5i64; }
                if builtin::libc_errno_get() != 91i32 { return -6i64; }
                if builtin::task_switch_worker().await { return -7i64; }
                builtin::task_yield().await;
                if handoff::worker_id() != destination || handoff::tls_exchange(44i32) != 44i32 {
                    return -8i64;
                }
                91i64
            }"""), *bind("move_once"),
            function("main", "() -> ExitStatus", """{
                let source = handoff::worker_id();
                if source <= 0i32 || handoff::tls_exchange(17i32) != 0i32 { return 1; }
                builtin::libc_errno_set(73i32);
                match builtin::task_run_movable_i64(handoff::move_once(source)) {
                    Some(91i64) => {},
                    Some(_) => return 2,
                    None => return 3,
                }
                if handoff::worker_id() != source || handoff::tls_exchange(17i32) != 17i32 { return 4; }
                if builtin::libc_errno_get() != 73i32 { return 5; }
                0
            }"""), *bind("main"),
        ]))
        report = client.call("verify_workspace", scope(edited))["report"]["report"]
        boundaries = {row["primitive"]: row for row in report["primitive_boundaries"]}
        for operation, blocks in [("task_run_movable_i64", True), ("task_switch_worker", False)]:
            row = boundaries[f"builtin__{operation}"]
            assert row["status"] == "ASSUMED", row
            assert row["primitive_contract"]["blocks_current_thread"] is blocks, row
        application = client.call("commit_workspace", scope(edited))
        refused = client.call("create_package", {"name": "handoff_refusal", "language_version": EDITION})
        nontransferable = client.call("apply_change_set", apply_request(
            refused["workspace_id"], 0, "handoff-refusal", [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
                function("borrow", "async (control: TaskCancelRef) -> I64", """{
                    builtin::task_switch_worker().await;
                    if builtin::task_cancel_requested(control) { 1i64 } else { 0i64 }
                }"""), *bind("borrow"),
                function("main", "() -> ExitStatus", """{
                    let control = builtin::task_cancel_new();
                    builtin::task_run_movable_i64(handoff_refusal::borrow(&control));
                    0
                }"""), *bind("main"),
            ],
        ))
        refused = client.call("commit_workspace", scope(nontransferable))
        rejected = client.call("build_package", {
            "snapshot_id": refused["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert rejected["code"] == "BuildFailed" and "cannot be sent between threads safely" in rejected["message"], rejected

    with server(executable, root / "handoff-fresh", python) as fresh:
        for snapshot in (builtin, application):
            imported = fresh.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            output = fresh.call("build_package", {
                "snapshot_id": application["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                "native_archives": {file_digest(archive): str(archive)},
            })
            assert {row["symbol"] for row in output["native_imports"].values()} == {
                "handoff_worker_id", "handoff_tls_exchange",
            }
            with step("command", f"run-stackless-handoff-{'optimized' if optimize else 'debug'}"):
                subprocess.run([output["artifact"]], check=True, timeout=12)
