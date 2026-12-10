"""Verify ordinary entry-point observations for a cancelled task."""

from pathlib import Path
import subprocess

from associated_operations_target import borrow, function, publish_as, version
from atomic_builtins import EDITION, publish
from libc_fixtures import PACKAGES
from mcp_e2e import apply_request, local, scope, server
from run_timing import step


def process_case(name, args, stdout, exit_code):
    return {"kind": "process_case", "predicate": {
        "id": name, "requirements": [name], "args": [arg.hex() for arg in args],
        "stdin": "", "stdout_sink": "capture", "stdout": stdout.hex(),
        "stderr": "", "exit": exit_code,
    }}


def author(client, builtin, stdlib, name, cases):
    workspace = client.call("create_package", {"name": "task_process", "language_version": EDITION})
    process = local("process")
    cleanup = "task_process.Cleanup"
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
        version(name),
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_contract", "id": "process", "rules": cases},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "pin_dependency", "name": "stdlib", "version": stdlib["version"], "expected_version": None},
        {"op": "put_structure", "id": "cleanup", "name": cleanup, "parents": [],
         "fields": [{"name": "enabled", "type": "Bool"}], "copy_policy": "forbidden", "cleanup": "dispose"},
        {"op": "bind_structure", "name": cleanup, "structure": local("cleanup"), "expected_structure": None},
        function("dispose", f"safe (self: {borrow(f'Structure<{cleanup}>', 'exclusive')}) -> Unit", r"""{
            if self.enabled {
                if let Ok(mut output) = stdlib::io::stdout() {
                    let _ = stdlib::io::write_all(&mut output, &b"cleanup\n"[..]);
                }
            }
        }"""), *publish_as("dispose", f"{cleanup}.dispose"),
        function("worker", "async (phase: AtomicRef<I64>, cancel: Bool) -> I64", """{
            let _marker = record::task_process::Cleanup { enabled: cancel };
            builtin::atomic_store_i64(phase, 1i64, SeqCst);
            builtin::task_yield().await;
            19i64
        }"""), *publish_as("worker"),
        function("peer", "async (phase: AtomicRef<I64>, control: TaskCancelRef, cancel: Bool) -> I64", """{
            if builtin::atomic_load_i64(phase, SeqCst) != 1i64 { return -1i64; }
            let completion = match builtin::task_completion(control) {
                Some(completion) => completion,
                None => return -2i64,
            };
            if builtin::task_completion_is_ready(&completion) { return -3i64; }
            if cancel && !builtin::task_cancel(control) { return -4i64; }
            builtin::task_completion_wait(&completion).await;
            if builtin::task_completion_is_ready(&completion) { 23i64 } else { -5i64 }
        }"""), *publish_as("peer"),
        function("slow", "async () -> I64", """{
            builtin::task_sleep_for(60_000u32).await;
            1i64
        }"""), *publish_as("slow"),
        function("main", "(args: LaunchArgs) -> ExitStatus", r"""{
            let arg_count = slice::len(args);
            let worker = builtin::task_cancel_new();
            let peer = builtin::task_cancel_new();
            if arg_count > 1 {
                builtin::task_run_pair_i64(task_process::slow(), task_process::slow());
                return 3;
            }
            let cancel = arg_count == 1;
            let phase = builtin::atomic_new_i64(0i64);
            match builtin::task_run_cancellable_pair_i64(
                &worker, task_process::worker(&phase, cancel),
                &peer, task_process::peer(&phase, &worker, cancel)) {
                Some(result) if result.first == None && result.second == Some(23i64) && cancel => 7,
                Some(result) if result.first == Some(19i64) && result.second == Some(23i64) && !cancel => {
                    let mut output = match stdlib::io::stdout() {
                        Ok(file) => file,
                        Err(_) => return 2,
                    };
                    match stdlib::io::write_all(&mut output, &b"ok\n"[..]) {
                        Ok(()) => 0,
                        Err(_) => 2,
                    }
                }
                _ => 1,
            }
        }""", process), *publish_as("main", contract=process),
    ]))
    return edited


def check_task_process_cases(executable, root):
    passing = [process_case("T15-process-ok", [], b"ok\n", 0),
               process_case("T15-process-cleanup", [b"cancel"], b"cleanup\n", 7)]
    with server(executable, root / "task-process-author") as client:
        catalog = []
        for name in ("builtin", "syscalls", "darwin_io", "stdlib"):
            path = str(PACKAGES / name)
            catalog.append({**client.call("import_package", {"path": path}), "package_path": path})
        builtin = publish(client.call, host_threads=True)
        stdlib = catalog[-1]
        edited = author(client, builtin, stdlib, "passes", passing)
        pending = client.call("verify_workspace", scope(edited))["report"]["report"]
        assert pending["status"] == "PROCESS_CASES_PENDING", pending
        assert pending["process_status"] == "NOT_RUN", pending
        pending_commit = client.call("commit_workspace", scope(edited), succeeds=False)
        assert pending_commit["code"] == "VerificationFailed", pending_commit
        request = {**scope(edited), "run_process_cases": True}
        verified = client.call("verify_workspace", request)["report"]["report"]
        assert verified["process_status"] == "PASSED", verified
        assert verified["formal_status"] == pending["formal_status"], verified
        assert {row["case"]["id"]: row["observed"] for row in verified["process_cases"]} == {
            case["predicate"]["id"]: {key: case["predicate"][key] for key in ("exit", "stdout", "stderr")}
            for case in passing
        }, verified
        committed = client.call("commit_workspace", request)

        for name, case, observation in (
            ("mismatch", process_case("T15-process-mismatch", [b"cancel"], b"wrong\n", 7),
             {"exit": 7, "stdout": b"cleanup\n".hex(), "stderr": ""}),
            ("timeout", process_case("T15-process-timeout", [b"wait", b"forever"], b"", 3),
             {"status": "TIMEOUT"}),
        ):
            negative = author(client, builtin, stdlib, name, [case])
            rejected = client.call("commit_workspace",
                                   {**scope(negative), "run_process_cases": True}, succeeds=False)
            assert rejected["code"] == "VerificationFailed", rejected
            failure, = rejected["verification"]["failures"]
            assert failure["kind"] == "process-case", failure
            assert failure["evidence"]["observed"] == observation, failure
            assert client.call("inspect_workspace", {"workspace_id": negative["workspace_id"]})["state"] == "open"

        invalid = author(client, builtin, stdlib, "callable-refusal", passing)
        rejected = client.call("apply_change_set", apply_request(invalid["workspace_id"], invalid["revision"],
                               "case-on-task", [
            function("invalid_task", "async () -> I64", "{ 0i64 }", invalid["identities"]["process"]),
        ]), succeeds=False)
        assert "a process case cannot be used as a callable function contract" in rejected["message"], rejected

    with server(executable, root / "task-process-fresh") as client:
        for snapshot in (*catalog, builtin, committed):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"], imported
        assert Path(committed["package_path"], "functions.dump").is_file()
        for optimize in (False, True):
            level = 3 if optimize else 0
            with step("scenario", f"task process case build O{level}"):
                artifact = client.call("build_package", {
                    "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })["artifact"]
            with step("process", f"task process case execute O{level}"):
                for case in passing:
                    predicate = case["predicate"]
                    result = subprocess.run([artifact, *map(bytes.fromhex, predicate["args"])],
                                            capture_output=True, timeout=10)
                    assert (result.returncode, result.stdout.hex(), result.stderr.hex()) == (
                        predicate["exit"], predicate["stdout"], predicate["stderr"],
                    ), result
