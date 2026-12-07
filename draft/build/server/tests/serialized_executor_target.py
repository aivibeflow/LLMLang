"""Check serialized local execution from an authored Linux package entry point."""

import subprocess

from mcp_e2e import apply_request, scope, server
from atomic_builtins import EDITION, publish
from libc_fixtures import PACKAGES, export
from run_timing import step


def author(client, builtin, syscalls):
    package = client.call("create_package", {"name": "serialized_executor", "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(package["workspace_id"], 0, "serialized-executor", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *({"op": "pin_dependency", "name": name, "version": snapshot["version"], "expected_version": None}
          for name, snapshot in (("builtin", builtin), ("syscalls", syscalls))),
        *export("worker_id", "safe () -> I64", "{ unsafe { syscalls::gettid() as I64 } }"),
        *export("enter", "(active: AtomicRef<I64>, trace: AtomicRef<I64>, owner: I64, event: I64) -> Bool", """{
            let acquired = builtin::atomic_compare_exchange_i64(active, 0i64, owner, SeqCst, SeqCst);
            acquired.success && builtin::atomic_exchange_i64(trace, event, SeqCst) == event - 1i64
        }"""),
        *export("leave", "(active: AtomicRef<I64>, trace: AtomicRef<I64>, owner: I64, event: I64) -> Bool", """{
            let previous = builtin::atomic_exchange_i64(trace, event, SeqCst);
            let released = builtin::atomic_compare_exchange_i64(active, owner, 0i64, SeqCst, SeqCst);
            released.success && previous == event - 1i64
        }"""),
        *export("sleeper", "async (active: AtomicRef<I64>, trace: AtomicRef<I64>, worker: I64, cancel: Bool) -> I64", """{
            if !serialized_executor::enter(active, trace, 1i64, 1i64)
                || serialized_executor::worker_id() != worker { return -1i64; }
            builtin::task_sleep_for(0u32).await;
            if !serialized_executor::leave(active, trace, 1i64, 2i64) { return -2i64; }
            let delay = if cancel { 4294967295u32 } else { 2u32 };
            builtin::task_sleep_for(delay).await;
            if cancel || !serialized_executor::enter(active, trace, 1i64, 5i64)
                || serialized_executor::worker_id() != worker { return -3i64; }
            if serialized_executor::leave(active, trace, 1i64, 6i64) { 17i64 } else { -4i64 }
        }"""),
        *export("peer", "async (active: AtomicRef<I64>, trace: AtomicRef<I64>, worker: I64, sleeper: TaskCancelRef, cancel: Bool) -> I64", """{
            let entered = serialized_executor::enter(active, trace, 2i64, 3i64);
            let completion = match builtin::task_completion(sleeper) {
                Some(completion) => completion,
                None => return -1i64,
            };
            let parked = !builtin::task_completion_is_ready(&completion);
            let requested = cancel && builtin::task_cancel(sleeper);
            if !entered || !parked || requested != cancel || serialized_executor::worker_id() != worker {
                return -2i64;
            }
            if !serialized_executor::leave(active, trace, 2i64, 4i64) { return -3i64; }
            if cancel {
                builtin::task_completion_wait(&completion).await;
                if !serialized_executor::enter(active, trace, 2i64, 5i64)
                    || !builtin::task_completion_is_ready(&completion)
                    || serialized_executor::worker_id() != worker { return -4i64; }
                if !serialized_executor::leave(active, trace, 2i64, 6i64) { return -5i64; }
            }
            29i64
        }"""),
        *export("run", "(cancel: Bool) -> Bool", """{
            let worker = serialized_executor::worker_id();
            if worker <= 0i64 { return false; }
            let active = builtin::atomic_new_i64(0i64);
            let trace = builtin::atomic_new_i64(0i64);
            let sleeper = builtin::task_cancel_new();
            let peer = builtin::task_cancel_new();
            let pair = match builtin::task_run_cancellable_pair_i64(
                &sleeper, serialized_executor::sleeper(&active, &trace, worker, cancel),
                &peer, serialized_executor::peer(&active, &trace, worker, &sleeper, cancel)) {
                Some(pair) => pair,
                None => return false,
            };
            let expected = if cancel { None } else { Some(17i64) };
            pair.first == expected && pair.second == Some(29i64)
                && builtin::atomic_load_i64(&trace, SeqCst) == 6i64
                && builtin::atomic_load_i64(&active, SeqCst) == 0i64
        }"""),
        *export("main", "() -> ExitStatus", """{
            if !serialized_executor::run(true) { return 1; }
            if serialized_executor::run(false) { 0 } else { 2 }
        }"""),
    ]))
    proof = client.call("verify_workspace", scope(edited))["report"]
    assert proof["ok"], proof
    return client.call("commit_workspace", scope(edited))


def check_serialized_executor(executable, root):
    with server(executable, root / "serialized-author") as client:
        catalog = {}
        for name in ("builtin", "syscalls"):
            path = str(PACKAGES / name)
            catalog[name] = {**client.call("import_package", {"path": path}), "package_path": path}
        builtin = publish(client.call, host_threads=True)
        app = author(client, builtin, catalog["syscalls"])
    with server(executable, root / "serialized-fresh") as client:
        for package in (*catalog.values(), builtin, app):
            loaded = client.call("import_package", {"path": package["package_path"]})
            assert loaded["snapshot_id"] == package["snapshot_id"], loaded
        for level in (0, 3):
            artifact = client.call("build_package", {
                "snapshot_id": app["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
            })["artifact"]
            with step("process", f"run-serialized-executor-O{level}"):
                subprocess.run([artifact], check=True, timeout=10)
