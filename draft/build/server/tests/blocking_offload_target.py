"""Drive a blocking C failure alongside a stackless sibling after fresh import."""

from pathlib import Path
import subprocess

from atomic_builtins import EDITION, publish
from c_import_target import binding, declaration, file_digest, make_archive
from local_tasks_target import bind, function
from mcp_e2e import apply_request, local, scope, server


def check_blocking_offload(executable, root, python):
    source = Path(__file__).with_name("fixtures") / "blocking_offload.c"
    archive = make_archive(root, "blocking_offload", source.read_text(), "-pthread")
    with server(executable, root / "offload-author", python) as client:
        builtin = publish(client.call, host_threads=True, libc=True, blocking_offload=True)
        workspace = client.call("create_package", {"name": "blocking_offload", "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "blocking-offload", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            declaration("prepare_c", "owner_prepare", archive), *binding("prepare_c", target=True),
            declaration("block_c", "blocking_failure", archive), *binding("block_c", target=True),
            declaration("release_c", "sibling_release", archive), *binding("release_c", target=True),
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
                        builtin::libc_errno_set(receipt.errno);
                        builtin::libc_errno_get() as I64
                    }
                    None => -2i64,
                }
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
                        if pair.first == 11i64 && pair.second == 17i64 &&
                            builtin::libc_errno_get() == 73i32 { 0 } else { 4 }
                    }
                    None => 5,
                }
            }"""), *bind("main"),
        ]))
        for key, entry, reason in [
            ("borrowed", "|| blocking_offload::block(11i32)", "zero-argument move closure"),
            ("extra-call", "move || blocking_offload::block(blocking_offload::release(34i32))",
             "zero-argument move closure"),
            ("async", "move || blocking_offload::left()", "concrete synchronous provider returning I64"),
        ]:
            refusal = client.call("apply_change_set", apply_request(workspace["workspace_id"], edited["revision"], key, [
                {**function("bad", "async () -> I64",
                            f"{{ builtin::task_offload_i64({entry}).await; 0i64 }}"),
                 "provided_contract": edited["identities"]["plain"]},
            ]), succeeds=False)
            assert reason in refusal["message"], refusal
        report = client.call("verify_workspace", scope(edited))["report"]["report"]
        boundary, = (row for row in report["primitive_boundaries"]
                     if row["primitive"] == "builtin__task_offload_i64")
        assert boundary["status"] == "ASSUMED"
        assert boundary["primitive_contract"]["blocks_current_thread"] is False
        application = client.call("commit_workspace", scope(edited))

    with server(executable, root / "offload-fresh", python) as fresh:
        for snapshot in (builtin, application):
            imported = fresh.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            output = fresh.call("build_package", {
                "snapshot_id": application["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                "native_archives": {file_digest(archive): str(archive)},
            })
            assert {row["symbol"] for row in output["native_imports"].values()} == {
                "owner_prepare", "blocking_failure", "sibling_release",
            }
            subprocess.run([output["artifact"]], check=True, timeout=12)
