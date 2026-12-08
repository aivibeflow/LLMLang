"""Exercise compiler-inserted checkpoints through the hosted MCP build."""

import subprocess

from atomic_builtins import EDITION, publish
from local_tasks_target import bind, function
from mcp_e2e import apply_request, local, scope, server


def author(client, builtin, name, countdown):
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    change = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        function("countdown", "() -> I64 effects(suspends)", countdown), *bind("countdown"),
        function("peer", "async (control: TaskCancelRef) -> I64", """{
            let completion = match builtin::task_completion(control) {
                Some(completion) => completion,
                None => return -1i64,
            };
            if builtin::task_completion_is_ready(&completion) { 22i64 } else { 11i64 }
        }"""), *bind("peer"),
        function("main", "() -> ExitStatus", f"""{{
            let first = builtin::task_cancel_new();
            let second = builtin::task_cancel_new();
            let result = builtin::task_run_cancellable_fiber_pair_i64(
                &first, || {name}::countdown(), &second, {name}::peer(&first));
            match result {{
                Some(pair) => {{
                    if pair.first != Some(19i64) {{ return 3; }}
                    if pair.second == Some(11i64) {{ return 0; }}
                    if pair.second == Some(22i64) {{ return 1; }}
                    2
                }},
                None => 4,
            }}
        }}"""), *bind("main"),
    ]))
    return client.call("commit_workspace", scope(change))


def check_pinned_heavy_loop(executable, root):
    countdown = """{
        let mut remaining: U64 = 2_000_000u64;
        while remaining > 0u64 {
            remaining = remaining - 1u64;
        }
        19i64
    }"""
    borrowed = """{
        let mut remaining: U64 = 2_000_000u64;
        let mut value: I64 = 19i64;
        let borrowed = &mut value;
        while remaining > 0u64 {
            remaining = remaining - 1u64;
        }
        *borrowed
    }"""
    with server(executable, root / "pinned-heavy-loop") as client:
        builtin = publish(client.call, pinned_fiber=True)
        admitted = author(client, builtin, "checked_loop", countdown)
        rejected = author(client, builtin, "borrowed_loop", borrowed)
        for snapshot in (builtin, admitted, rejected):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"]

        for optimize in (False, True):
            args = {"snapshot_id": admitted["snapshot_id"], "target": "linux-x86_64", "optimize": optimize}
            ordinary = client.call("build_package", args)
            heavy = client.call("build_package", {**args, "pinned_heavy_loop": "checked_loop.countdown"})
            assert heavy["artifact"] != ordinary["artifact"]
            # The same peer sees completion under the ordinary scheduler and
            # sees an unsettled fiber when an inserted checkpoint runs first.
            assert subprocess.run([ordinary["artifact"]], timeout=10).returncode == 1
            subprocess.run([heavy["artifact"]], check=True, timeout=10)

            args["snapshot_id"] = rejected["snapshot_id"]
            ordinary = client.call("build_package", args)
            assert subprocess.run([ordinary["artifact"]], timeout=10).returncode == 1
            refusal = client.call("build_package", {**args, "pinned_heavy_loop": "borrowed_loop.countdown"},
                                  succeeds=False)
            assert "unsupported pinned heavy loop shape" in refusal["message"], refusal
