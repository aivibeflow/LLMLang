"""Hosted Linux worker switches, exact fiber activations and provider replay."""
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from atomic_builtins import EDITION, publish
from libc_fixtures import publish_scoped_errno
from local_tasks_target import bind, function
from mcp_e2e import apply_request, scope
from pinned_fiber_target import author
from unified_duplicates_e2e import session


def verify(client, edit):
    reply = client.call("verify_workspace", scope(edit))
    assert reply["report"]["ok"]
    view = reply["scheduling_projection"]
    assert view["native"] == "UNCHECKED" and view["target"] == "linux-x86_64"
    return view, reply["report"]["report"]["primitive_boundaries"]


def imported(client, builtin, app, ids):
    package = client.call("create_package", {"name": "resume_client", "language_version": EDITION})
    edit = client.call("apply_change_set", apply_request(package["workspace_id"], 0, "consumer", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "pin_dependency", "name": "pinned_fiber", "version": app["version"], "expected_version": None},
        function("driver", "() -> I64", """{
            match builtin::task_run_movable_fiber_i64(|| pinned_fiber::movable_handoff_without_return()) {
                Some(value) => value, None => -1i64,
            }
        }"""), *bind("driver"),
    ]))
    view, _ = verify(client, edit)
    rows = view["functions"]
    driver = rows[edit["identities"]["driver"]]
    target = ids["movable_handoff_without_return"]
    assert driver["known_may_mask"] == 16 and rows[target]["known_may_mask"] == 2
    assert driver["submitted"] == [
        ["builtin::task_run_movable_fiber_i64 fiber -> pinned_fiber::movable_handoff_without_return", target]]
    assert not driver["inline"]
    client.call("commit_workspace", scope(edit))
    return view


def exercise(binary, root, store):
    with session(binary, root / "author", store) as client:
        builtin = publish(client.call, pinned_fiber=True, libc=True, movable_scope=True,
                          stackful_timer=True, mixed_movable_fiber=True)
        libc = publish_scoped_errno(client.call, builtin)
        app = author(client, builtin, libc)
        package = Path(app["package_path"])
        interfaces = {r["interfaceHash"]: r["name"] for r in json.loads((package / "interfaces.json").read_text())}
        bindings = {interfaces[r["interfaceHash"]]: r for r in json.loads((package / "bindings.json").read_text())}
        ids = {name: row["implHash"] for name, row in bindings.items()}
        opened = client.call("open_workspace", {"snapshot_id": app["snapshot_id"]})
        view, receipts = verify(client, opened)
        rows = view["functions"]
        main = rows[ids["main"]]
        for runner, name in [
            ("task_run_movable_fiber_i64", "movable_entry"),
            ("task_run_movable_fiber_with_peer_i64", "movable_entry"),
            ("task_run_cancellable_movable_fiber_pair_i64", "movable_return_cancel_entry"),
        ]:
            assert [f"builtin::{runner} fiber -> pinned_fiber::{name}", ids[name]] in main["submitted"]
            assert ids[name] not in {child for _, child in main["inline"]}
        assert ["builtin::task_run_movable_fiber_with_peer_i64 task -> pinned_fiber::movable_peer",
                ids["movable_peer"]] in main["submitted"]
        assert ["builtin::task_run_cancellable_fiber_pair_i64 fiber -> pinned_fiber::completion_entry",
                ids["completion_entry"]] in rows[ids["completion_case"]]["submitted"]
        assert rows[ids["movable_handoff_without_return"]]["known_may_mask"] == 2
        assert rows[ids["movable_peer"]]["known_may_mask"] == 2
        assert rows[ids["movable_cancel_entry"]]["known_may_mask"] == 6
        assert rows[ids["request_movable_cancel"]]["known_may_mask"] == 16
        runtimes = set()
        for op, caller in [
            ("task_switch_worker", "movable_peer"),
            ("task_fiber_switch_worker", "move_at_depth"),
            ("task_fiber_return_worker", "movable_return_cancel_entry"),
            ("task_request_movable_fiber_cancel", "request_movable_cancel"),
        ]:
            receipt, = (r for r in receipts if r["primitive"] == "builtin__" + op)
            assert receipt["status"] == "ASSUMED"
            assert receipt["target"] == {"arch": "x86_64", "os": "linux"}
            assert receipt["primitive_contract_hash"].startswith("sha256:")
            runtimes.add(receipt["primitive_runtime_digest"])
            edge, = (e for e in receipt["calls"] if e["caller_impl_hash"] == ids[caller])
            assert edge["callee_impl_hash"] == receipt["implementation_hash"]
            assert edge["caller_required_contract_hash"] == receipt["contract_hash"]
            assert edge["verification_context_hash"] and edge["obligation_hash"]
        assert len(runtimes) == 1
    with session(binary, root / "restore", store) as client:
        for selected in (builtin, libc, app):
            restored = client.call("import_package", {"path": selected["package_path"]})
            assert restored["snapshot_id"] == selected["snapshot_id"]
        opened = client.call("open_workspace", {"snapshot_id": app["snapshot_id"]})
        assert verify(client, opened) == (view, receipts)
        for level in (0, 3):
            built = client.call("build_package", {"snapshot_id": app["snapshot_id"],
                                 "target": "linux-x86_64", "optimize": bool(level)})
            assert built["verification_status"] == "unchecked"
            subprocess.run([built["artifact"]], check=True, timeout=15)
        consumer = imported(client, builtin, app, ids)
        label = "movable_handoff_without_return"
        old = ids[label]
        new = ids["movable_without_transfer"]
        plain = rows[old]["contract"]
        direct = function("direct", "() -> I64", """{
            match builtin::task_run_movable_fiber_i64(|| call("%s", "%s")) {
                Some(value) => value, None => -1i64,
            }
        }""" % (old, plain))
        direct["provided_contract"] = plain
        edit = client.call("apply_change_set", apply_request(opened["workspace_id"], opened["revision"], "change", [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            {"op": "bind", "interface": bindings[label]["interfaceHash"],
             "implementation": new, "expected_implementation": old}, direct,
        ]))
        changed, _ = verify(client, edit)
        assert changed["context"] != view["context"]
        submissions = changed["functions"][ids["main"]]["submitted"]
        assert [f"builtin::task_run_cancellable_movable_fiber_pair_i64 fiber -> pinned_fiber::{label}", new] in submissions
        assert old not in {child for _, child in submissions}
        assert changed["functions"][edit["identities"]["direct"]]["submitted"] == [
            [f"builtin::task_run_movable_fiber_i64 fiber -> {old}", old]]
        print(store, app["snapshot_id"], len(receipts), flush=True)
        return view, receipts, changed, consumer


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        results = [exercise(Path(sys.argv[1]).resolve(), Path(tmp) / store, store) for store in ("file", "sqlite")]
        assert results[0] == results[1]
