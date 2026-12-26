"""Check fixed heavy placement among ordinary launches through HTTP MCP."""
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from unified_duplicates_e2e import session
from atomic_builtins import EDITION, publish
from local_tasks_target import bind, function
from mcp_e2e import apply_request, scope
from resume_context_e2e import verify


def author(client, builtin):
    workspace = client.call("create_package", {"name": "placement", "language_version": EDITION})
    body = """{
        let mut remaining: U64 = 2_000_000u64;
        while remaining > 0u64 { remaining = remaining - 1u64; }
        19i64
    }"""
    edit = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "placement", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        function("single", "() -> I64 effects(suspends)", body), *bind("single"),
        function("repeated", "() -> I64 effects(suspends)", body.replace("19i64", "17i64")), *bind("repeated"),
        function("alien", "() -> I64 effects(suspends, movable)", "{ 19i64 }"), *bind("alien"),
        function("peer", "async (control: TaskCancelRef) -> I64", """{
            let completion = match builtin::task_completion(control) {
                Some(view) => view, None => return -1i64,
            };
            if builtin::task_completion_is_ready(&completion) { 22i64 } else { 11i64 }
        }"""), *bind("peer"),
        function("main", "() -> ExitStatus", """{
            let mut left: U64 = 2u64;
            while left > 0u64 {
                let a = builtin::task_cancel_new();
                let b = builtin::task_cancel_new();
                let result = builtin::task_run_cancellable_fiber_pair_i64(
                    &a, || placement::repeated(), &b, placement::peer(&a));
                match result {
                    Some(pair) => {
                        if pair.first != Some(17i64) { return 3; }
                        if pair.second != Some(22i64) { return 4; }
                    },
                    None => return 5,
                }
                left = left - 1u64;
            }
            let first = builtin::task_cancel_new();
            let second = builtin::task_cancel_new();
            let outcome = builtin::task_run_cancellable_fiber_pair_i64(
                &first, || placement::single(), &second, placement::peer(&first));
            match outcome {
                Some(pair) => {
                    if pair.first != Some(19i64) { return 6; }
                    if pair.second == Some(11i64) { return 0; }
                    if pair.second == Some(22i64) { return 1; }
                    7
                },
                None => 8,
            }
        }"""), *bind("main"),
    ]))
    view, receipts = verify(client, edit)
    ids = edit["identities"]
    main = view["functions"][ids["main"]]
    runner = "task_run_cancellable_fiber_pair_i64"
    for name in ("single", "repeated"):
        assert [f"builtin::{runner} fiber -> placement::{name}", ids[name]] in main["submitted"]
    receipt, = (row for row in receipts if row["primitive"] == "builtin__" + runner)
    assert receipt["status"] == "ASSUMED" and receipt["primitive_runtime_digest"]
    assert receipt["calls"]
    for edge in receipt["calls"]:
        assert edge["caller_impl_hash"] == ids["main"]
        assert edge["callee_impl_hash"] == receipt["implementation_hash"]
        assert edge["caller_required_contract_hash"] == receipt["contract_hash"]
    return client.call("commit_workspace", scope(edit)), (view, receipts)


def exercise(binary, root, store):
    with session(binary, root / "author", store) as client:
        builtin = publish(client.call, pinned_fiber=True)
        app, evidence = author(client, builtin)
    with session(binary, root / "restore", store) as client:
        for snapshot in (builtin, app):
            restored = client.call("import_package", {"path": snapshot["package_path"]})
            assert restored["snapshot_id"] == snapshot["snapshot_id"]
        selected = {"snapshot_id": app["snapshot_id"]}
        opened = client.call("open_workspace", selected)
        assert verify(client, opened) == evidence
        base = {**selected, "target": "linux-x86_64"}
        profile = {"pinned_heavy_loop": "placement.single"}
        for options, reason in [
            ({"pinned_heavy_loop": "placement.alien"}, "safe zero-argument pinned"),
            ({"pinned_heavy_loop": "placement.peer"}, "safe zero-argument pinned"),
            ({"pinned_heavy_loop": "placement.absent"}, "selected provider export"),
            ({**profile, "runtime_profile": "independent"}, "requires a hosted"),
            ({**profile, "artifact_kind": "c_shared"}, "requires a hosted"),
        ]:
            error = client.call("build_package", {**base, **options}, succeeds=False)
            assert reason in error["message"], error
        for optimize in (False, True):
            args = {**base, "optimize": optimize}
            images = {}
            for options, expected in [({}, 1), ({**profile, "pinned_heavy_policy": "uniform"}, 0)]:
                built = client.call("build_package", {**args, **options})
                assert built["verification_status"] == "unchecked"
                path = Path(built["artifact"])
                observed = subprocess.run([path], timeout=15).returncode
                assert observed == expected, (store, optimize, options, observed)
                images[path] = path.read_bytes()
            assert len(images) == 2
            for policy in ("fifo", "uniform", "fair-share"):
                error = client.call("build_package", {
                    **args, "pinned_heavy_loop": "placement.repeated", "pinned_heavy_policy": policy,
                }, succeeds=False)
                assert "outside repeating control flow" in error["message"], error
            assert all(path.read_bytes() == data for path, data in images.items())
            print(store, optimize, "placement OK", flush=True)
        assert verify(client, opened) == evidence
        return evidence


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        results = [exercise(Path(sys.argv[1]).resolve(), Path(tmp) / store, store) for store in ("file", "sqlite")]
        assert results[0] == results[1]
