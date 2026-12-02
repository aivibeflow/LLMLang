"""Drive a blocking C failure alongside a stackless sibling after fresh import."""

import os
from pathlib import Path
import subprocess

from libc_packages import EDITION, publish
from c_import_target import binding, declaration, file_digest, make_archive
from local_tasks_target import bind, function
from mcp_e2e import apply_request, scope, server
from run_timing import step


def check_blocking_offload(executable, root, python):
    source = Path(__file__).with_name("fixtures") / "blocking_offload.c"
    with step("command", "compile-blocking-offload-c"):
        archive = make_archive(root, "blocking_offload", source.read_text(), "-pthread", "-O2")
    with server(executable, root / "offload-author", python) as client:
        packages = publish(client.call, blocking_offload=True)
        builtin = packages["builtin"]
        workspace = client.call("create_package", {"name": "blocking_offload", "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "blocking-offload", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            declaration("prepare_c", "owner_prepare", archive), *binding("prepare_c", target=True),
            declaration("block_c", "blocking_failure", archive), *binding("block_c", target=True),
            declaration("release_c", "sibling_release", archive), *binding("release_c", target=True),
            declaration("block_libc_c", "blocking_libc_failure", archive), *binding("block_libc_c", target=True),
            function("block_libc", "(error: I32) -> I64", "{ blocking_offload::block_libc_c(error) as I64 }"),
            *bind("block_libc"),
            function("block", "(value: I32) -> I64", "{ blocking_offload::block_c(value) as I64 }"),
            *bind("block"),
            function("release", "(value: I32) -> I32", "{ blocking_offload::release_c(value) }"),
            *bind("release"),
            function("left", "async () -> I64", """{
                builtin::libc_errno_set(71i32);
                let error = 11i32;
                match builtin::task_offload_i64(move || blocking_offload::block(error)).await {
                    Some(receipt) => {
                        if receipt.value != -1i64 || receipt.errno != error
                            || builtin::libc_errno_get() != 71i32 { return -1i64; }
                    }
                    None => return -2i64,
                }
                let shared_error = 9i32;
                // With two workers, repeated invocations must reuse a worker's slot.
                let mut remaining = 3i32;
                let mut delivered = 0i32;
                while remaining > 0i32 {
                    match builtin::task_offload_libc_i64(move || blocking_offload::block_libc(shared_error)).await {
                        Some(receipt) if receipt.value == -1i64 && receipt.errno == shared_error => {
                            delivered = receipt.errno;
                        },
                        _ => return -4i64,
                    }
                    if builtin::libc_errno_get() != 71i32 { return -5i64; }
                    remaining -= 1i32;
                }
                builtin::libc_errno_set(delivered);
                builtin::libc_errno_get() as I64
            }"""), *bind("left"),
            function("right", "async () -> I64", """{
                builtin::libc_errno_set(72i32);
                let mut status = blocking_offload::release(34i32);
                while status == 0i32 {
                    builtin::task_yield().await;
                    status = blocking_offload::release(34i32);
                }
                if status == 1i32 && builtin::libc_errno_get() == 72i32 { 17i64 } else { -3i64 }
            }"""), *bind("right"),
            function("main", "() -> ExitStatus", """{
                blocking_offload::prepare_c(34i32);
                builtin::libc_errno_set(73i32);
                match builtin::task_run_pair_i64(blocking_offload::left(), blocking_offload::right()) {
                    Some(pair) => {
                        if pair.first == 9i64 && pair.second == 17i64 &&
                            builtin::libc_errno_get() == 73i32 { 0 } else { 4 }
                    }
                    None => 5,
                }
            }"""), *bind("main"),
        ]))
        for key, operation, entry, reason in [
            ("borrowed", "task_offload_i64", "|| blocking_offload::block(11i32)", "zero-argument move closure"),
            ("extra-call", "task_offload_i64", "move || blocking_offload::block(blocking_offload::release(34i32))",
             "zero-argument move closure"),
            ("async", "task_offload_libc_i64", "move || blocking_offload::left()", "concrete synchronous provider returning I64"),
        ]:
            refusal = client.call("apply_change_set", apply_request(workspace["workspace_id"], edited["revision"], key, [
                {**function("bad", "async () -> I64",
                            f"{{ builtin::{operation}({entry}).await; 0i64 }}"),
                 "provided_contract": edited["identities"]["plain"]},
            ]), succeeds=False)
            assert reason in refusal["message"], refusal
        report = client.call("verify_workspace", scope(edited))["report"]["report"]
        for name, errno in (("task_offload_i64", "host"), ("task_offload_libc_i64", "llmlang_libc")):
            boundary, = (row for row in report["primitive_boundaries"] if row["primitive"] == f"builtin__{name}")
            assert boundary["status"] == "ASSUMED"
            contract = boundary["primitive_contract"]
            assert contract["blocks_current_thread"] is False
            assert contract["operation"].endswith(f"_{errno}_errno_receipt")
        application = client.call("commit_workspace", scope(edited))

    with server(executable, root / "offload-fresh", python) as fresh:
        for snapshot in (*packages.values(), application):
            imported = fresh.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            target = {"target": "linux-x86_64", "optimize": optimize}
            library = fresh.call("build_package", {
                **target, "snapshot_id": packages["libc"]["snapshot_id"], "artifact_kind": "c_shared",
            })
            output = fresh.call("build_package", {
                **target, "snapshot_id": application["snapshot_id"],
                "native_archives": {file_digest(archive): str(archive)},
            })
            assert {row["symbol"] for row in output["native_imports"].values()} == {
                "owner_prepare", "blocking_failure", "sibling_release", "blocking_libc_failure",
            }
            assert output["runtime_provider"] == library["runtime_provider"]
            label = "optimized" if optimize else "debug"
            with step("command", f"run-blocking-offload-{label}"):
                subprocess.run([output["artifact"]], check=True, timeout=12, env={
                    **os.environ, "LLMLANG_TEST_BLOCKING_LIBC_PATH": library["artifact"],
                })
