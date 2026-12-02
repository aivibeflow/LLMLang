"""Exercise a pinned stackful task through MCP and the native Linux backend."""

import os
from pathlib import Path
import subprocess

from mcp_e2e import apply_request, local, scope, server
from atomic_builtins import EDITION, publish
from local_tasks_target import bind, function
import run_timing


def author(client, builtin):
    workspace = client.call("create_package", {"name": "pinned_fiber", "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "fiber", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        function("recurse", "(depth: I64) -> I64 effects(suspends)", """{
            if depth == 0i64 {
                if builtin::task_fiber_yield() { 7i64 } else { -100i64 }
            } else {
                let live = depth * 2i64;
                pinned_fiber::recurse(depth - 1i64) + live
            }
        }"""), *bind("recurse"),
        function("entry", "() -> I64 effects(suspends)", """{
            if builtin::libc_errno_get() != 0i32 { return -1i64; }
            builtin::libc_errno_set(9i32);
            let result = pinned_fiber::recurse(3i64);
            if builtin::libc_errno_get() == 9i32 { result } else { -2i64 }
        }"""), *bind("entry"),
        function("peer", "async () -> I64", """{
            if builtin::libc_errno_get() != 0i32 { return -3i64; }
            builtin::libc_errno_set(11i32);
            builtin::task_yield().await;
            if builtin::libc_errno_get() == 11i32 { 23i64 } else { -4i64 }
        }"""), *bind("peer"),
        function("main", "() -> ExitStatus", """{
            builtin::libc_errno_set(75i32);
            match builtin::task_run_fiber_pair_i64(|| pinned_fiber::entry(), pinned_fiber::peer()) {
                Some(pair) if pair.first == 19i64 && pair.second == 23i64
                    && builtin::libc_errno_get() == 75i32 => 0,
                _ => 1,
            }
        }"""), *bind("main"),
    ]))
    for label, signature, body, message in (
        ("ordinary", "() -> I64", """{
            builtin::task_run_fiber_pair_i64(|| pinned_fiber::entry(), pinned_fiber::peer());
            pinned_fiber::entry()
        }""", "stackful suspension requires a declared suspending caller"),
        ("wrong-entry", "() -> I64", """{
            builtin::task_run_fiber_pair_i64(|| builtin::task_fiber_yield(), pinned_fiber::peer());
            0i64
        }""", "fiber entry requires a provider with signature"),
        ("async-driver", "async () -> I64", """{
            builtin::task_run_fiber_pair_i64(|| pinned_fiber::entry(), pinned_fiber::peer());
            0i64
        }""", "can block the OS thread and requires a synchronous body"),
        ("bad-closure", "() -> I64", """{
            builtin::task_run_fiber_pair_i64(|| 7i64, pinned_fiber::peer());
            0i64
        }""", "fiber entry requires a zero-argument closure"),
    ):
        bad = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], edited["revision"], label, [
                {**function("bad", signature, body), "provided_contract": edited["identities"]["plain"]},
            ]), succeeds=False)
        assert message in bad["message"], bad
    evidence = client.call("verify_workspace", scope(edited))["report"]["report"]
    fiber = {row["primitive"]: row for row in evidence["primitive_boundaries"]
             if row["primitive"] in {"builtin__task_fiber_yield", "builtin__task_run_fiber_pair_i64"}}
    assert set(fiber) == {"builtin__task_fiber_yield", "builtin__task_run_fiber_pair_i64"}, fiber
    assert all(row["status"] == "ASSUMED" and row["calls"] for row in fiber.values()), fiber
    return client.call("commit_workspace", scope(edited))


def check_pinned_fiber(executable, root, python):
    with server(executable, root / "pinned-fiber-author", python) as client:
        builtin = publish(client.call, pinned_fiber=True, libc=True)
        app = author(client, builtin)
    with server(executable, root / "pinned-fiber-import", python) as client:
        for snapshot in (builtin, app):
            loaded = client.call("import_package", {"path": snapshot["package_path"]})
            assert loaded["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            with run_timing.step("native", f"pinned-fiber-opt-{optimize}"):
                built = client.call("build_package", {
                    "snapshot_id": app["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })
                subprocess.run([built["artifact"]], check=True, timeout=10)

    runtime = Path(__file__).resolve().parents[3] / "src/server"
    harness = root / "pinned-fiber-runtime.rs"
    harness.write_text(
        f'#[path = "{runtime / "native_fiber_stack.rs"}"]\nmod native_fiber_stack;\n'
        f'#[path = "{runtime / "native_local_tasks.rs"}"]\nmod native_local_tasks;\n',
        encoding="utf-8",
    )
    rustc = os.environ.get("RUSTC", "rustc")
    for level in ("0", "3"):
        with run_timing.step("native", f"pinned-fiber-abi-{level}"):
            binary = root / f"pinned-fiber-abi-{level}"
            subprocess.run([rustc, "--edition=2021", "--test", "--cfg", "llmlang_stackful", "-C", f"opt-level={level}",
                            harness, "-o", binary], check=True, timeout=30)
            subprocess.run([binary], check=True, timeout=15)
