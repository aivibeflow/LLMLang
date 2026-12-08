"""Exercise the LLMLang local semaphore and its placement boundary."""

import subprocess

from mcp_e2e import apply_request, scope, server
from atomic_builtins import EDITION, publish as publish_builtin
from libc_fixtures import export, publish_package
from local_semaphore_package import publish as publish_semaphore
from run_timing import step


def author(client, builtin, semaphore):
    package = client.call("create_package", {"name": "semaphore_case", "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(package["workspace_id"], 0, "semaphore", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *({"op": "pin_dependency", "name": name, "version": selected["version"], "expected_version": None}
          for name, selected in (("builtin", builtin), ("local_semaphore", semaphore))),
        *export("waiter", "async (semaphore: TaskConditionI64Ref, trace: AtomicRef<I64>) -> I64", """{
            builtin::atomic_store_i64(trace, 1i64, SeqCst);
            if !local_semaphore::acquire(semaphore).await { return 13i64; }
            builtin::atomic_store_i64(trace, 2i64, SeqCst);
            7i64
        }"""),
        *export("competitor", "async (semaphore: TaskConditionI64Ref, waiter: TaskCancelRef, trace: AtomicRef<I64>, cancel: Bool, release_before: Bool) -> I64", """{
            let completed = match builtin::task_completion(waiter) {
                Some(completed) => completed,
                None => return -1i64,
            };
            if builtin::atomic_load_i64(trace, SeqCst) != 1i64
                || builtin::task_completion_is_ready(&completed) { return -2i64; }
            if release_before && !local_semaphore::release(semaphore).await { return -3i64; }
            if cancel && !builtin::task_cancel(waiter) { return -4i64; }
            builtin::task_completion_wait(&completed).await;
            if cancel {
                if builtin::atomic_load_i64(trace, SeqCst) != 1i64 { return -5i64; }
                if !release_before && !local_semaphore::release(semaphore).await { return -6i64; }
                if !local_semaphore::acquire(semaphore).await { return -7i64; }
            } else if builtin::atomic_load_i64(trace, SeqCst) != 2i64 { return -8i64; }
            if local_semaphore::try_acquire(semaphore).await { -9i64 } else { 41i64 }
        }"""),
        *export("cancellation_case", "(cancel: Bool, release_before: Bool) -> Bool", """{
            let semaphore = local_semaphore::new(0u32);
            let waiter = builtin::task_cancel_new();
            let competitor = builtin::task_cancel_new();
            let trace = builtin::atomic_new_i64(0i64);
            match builtin::task_run_cancellable_pair_i64(
                &waiter, semaphore_case::waiter(&semaphore, &trace),
                &competitor, semaphore_case::competitor(&semaphore, &waiter, &trace, cancel, release_before)) {
                Some(pair) if cancel => pair.first == None && pair.second == Some(41i64),
                Some(pair) => pair.first == Some(7i64) && pair.second == Some(41i64),
                None => false,
            }
        }"""),
        *export("close_waiting", "async (semaphore: TaskConditionI64Ref, trace: AtomicRef<I64>) -> I64", """{
            if builtin::atomic_load_i64(trace, SeqCst) != 1i64 { return -1i64; }
            if !local_semaphore::close(semaphore).await || local_semaphore::close(semaphore).await
                || local_semaphore::release(semaphore).await || local_semaphore::try_acquire(semaphore).await {
                return -2i64;
            }
            23i64
        }"""),
        *export("close_case", "() -> Bool", """{
            let trace = builtin::atomic_new_i64(0i64);
            let semaphore = local_semaphore::new(0u32);
            match builtin::task_run_pair_i64(
                semaphore_case::waiter(&semaphore, &trace), semaphore_case::close_waiting(&semaphore, &trace)) {
                Some(pair) => pair.first == 13i64 && pair.second == 23i64,
                None => false,
            }
        }"""),
        *export("limit", "async (semaphore: TaskConditionI64Ref) -> I64", """{
            if local_semaphore::release(semaphore).await || !local_semaphore::try_acquire(semaphore).await
                || !local_semaphore::release(semaphore).await || local_semaphore::release(semaphore).await {
                return -1i64;
            }
            29i64
        }"""),
        *export("leaf", "async () -> I64", "{ 31i64 }"),
        *export("main", "() -> ExitStatus", """{
            if !semaphore_case::cancellation_case(true, false) { return 1; }
            if !semaphore_case::cancellation_case(true, true) { return 2; }
            if !semaphore_case::cancellation_case(false, true) { return 3; }
            if !semaphore_case::close_case() { return 4; }
            let full = local_semaphore::new(4294967295u32);
            match builtin::task_run_pair_i64(semaphore_case::limit(&full), semaphore_case::leaf()) {
                Some(pair) if pair.first == 29i64 && pair.second == 31i64 => 0,
                _ => 5,
            }
        }"""),
    ]))
    proof = client.call("verify_workspace", scope(edited))["report"]
    assert proof["ok"], proof
    return client.call("commit_workspace", scope(edited))


def check_local_semaphore(executable, root):
    with server(executable, root / "semaphore-author") as client:
        builtin = publish_builtin(client.call, host_threads=True, local_condition=True, stackless_handoff=True)
        semaphore = publish_semaphore(client.call, builtin["version"])
        assert semaphore["version"] == f"1.{builtin['version']}", semaphore
        app = author(client, builtin, semaphore)
        refused = publish_package(client.call, "semaphore_movable_refusal", {
            "builtin": builtin, "local_semaphore": semaphore,
        }, [
            *export("claim", "async (semaphore: TaskConditionI64Ref) -> I64", """{
                if local_semaphore::acquire(semaphore).await { 1i64 } else { 0i64 }
            }"""),
            *export("main", "() -> ExitStatus", """{
                let semaphore = local_semaphore::new(1u32);
                builtin::task_run_movable_i64(semaphore_movable_refusal::claim(&semaphore));
                0
            }"""),
        ])
    with server(executable, root / "semaphore-fresh") as client:
        for package in (builtin, semaphore, app, refused):
            restored = client.call("import_package", {"path": package["package_path"]})
            assert restored["snapshot_id"] == package["snapshot_id"], restored
        for level in (0, 3):
            artifact = client.call("build_package", {
                "snapshot_id": app["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
            })["artifact"]
            with step("process", f"run-local-semaphore-O{level}"):
                subprocess.run([artifact], check=True, timeout=10)
        result = client.call("build_package", {
            "snapshot_id": refused["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=False)
        assert result["code"] == "BuildFailed" and "cannot be sent between threads safely" in result["message"], result
