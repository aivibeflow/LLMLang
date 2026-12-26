"""ADR-070 source evidence. Never run the sleeping wrapper."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from atomic_builtins import EDITION
from local_tasks_target import bind, function
from mcp_e2e import DRAFT, apply_request, scope
from verification_maintained_cache import session


def providers(client):
    for name in ("builtin", "syscalls"):
        result = client.call("import_package", {"path": str(DRAFT / "packages" / name)})
    return result


def projection(client, edit):
    result = client.call("verify_workspace", scope(edit))
    assert result["report"]["ok"], result["report"]
    view = result["scheduling_projection"]
    assert view["native"] == "UNCHECKED"
    return view


def consumer(client, provider, ids, view):
    wid = client.call("create_package", {"name": "consumer", "language_version": EDITION})["workspace_id"]
    edit = client.call("apply_change_set", apply_request(wid, 0, "consume", [
        {"op": "pin_dependency", "name": "os_effects", "version": provider["version"], "expected_version": None},
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        function("relay", "() -> I64", "{ os_effects::sleep() }"), *bind("relay"),
        function("run", "async () -> I64", "{ os_effects::forward() }"), *bind("run"),
    ]))
    pins = edit["identities"]
    bad = function("invalid", "() -> I64 effects(suspends)", "{ consumer::relay() }")
    bad["provided_contract"] = pins["plain"]
    error = client.call("apply_change_set", apply_request(wid, edit["revision"], "invalid", [bad]), succeeds=False)
    assert "consumer::relay -> os_effects::sleep -> syscalls::pause" in error["message"], error
    result = projection(client, edit)
    rows = result["functions"]
    assert rows[pins["run"]]["known_may_mask"] == 9
    assert rows[pins["relay"]]["known_may_mask"] == 17
    for name in ("sleep", "selected"):
        assert rows[ids[name]]["syscall_receipts"] == view["functions"][ids[name]]["syscall_receipts"]
    client.call("commit_workspace", scope(edit))
    return result


def check(binary, root, store):
    with session(binary, root / "work", store) as (client, _):
        syscalls = providers(client)
        version, = json.loads((DRAFT / "packages/syscalls/versions.json").read_text())
        assert version["version"] == syscalls["version"]
        workspace = client.call("create_package", {"name": "os_effects", "language_version": EDITION})["workspace_id"]
        ops = [
            {"op": "pin_dependency", "name": "syscalls", "version": syscalls["version"], "expected_version": None},
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
        ]
        for name, syscall in (("selected", "sched_yield"), ("sleep", "pause"), ("other", "gettid")):
            body = "{ unsafe { syscalls::" + syscall + "() as I64 } }"
            ops.extend([function(name, "safe () -> I64", body), *bind(name)])
        ops.extend([
            function("forward", "() -> I64", "{ os_effects::selected() }"), *bind("forward"),
            function("worker", "async (flag: Bool) -> I64",
                     "{ if flag { return os_effects::forward(); } 0i64 }"), *bind("worker"),
        ])
        edit = client.call("apply_change_set", apply_request(workspace, 0, "initial", ops))
        ids = edit["identities"]
        view = projection(client, edit)
        rows = view["functions"]
        for name, mask in (("selected", 9), ("sleep", 17), ("other", 1), ("forward", 9), ("worker", 9)):
            row = rows[ids[name]]
            assert [row["known_may_mask"], row["unknown_mask"]] == [mask, 31 ^ mask], row
            assert row["forbids"]["kernel_entry"]["status"] == "disallowed"
            assert row["forbids"]["thread_block"]["status"] == ("disallowed" if name == "sleep" else "unresolved")
            if name in ("selected", "sleep"):
                pin, = row["pins"]
                assert row["syscall_receipts"][pin["callee_impl_hash"]].startswith("sha256:")
                binding = pin["binding"]
                assert binding["interface"]["version_hash"] == version["versionHash"]
                assert (binding["target_arch"], binding["target_os"]) == ("x86_64", "linux")
        assert rows[ids["worker"]]["compatibility"]["status"] == "unresolved"
        assert "syscall_receipts" not in rows[ids["other"]]

        def rebind(name):
            return {"op": "bind", "interface": ids["selected_api"], "implementation": ids[name],
                    "expected_implementation": ids["selected"]}

        def reject(label, op, path):
            error = client.call("apply_change_set", apply_request(workspace, edit["revision"], label, [op]),
                                succeeds=False)
            if label.startswith("movable"):
                assert "explicitly movable direct provider" in error["message"], error
            else:
                assert "thread_block" in error["message"] and path in error["message"], (label, error)
            assert client.call("inspect_workspace", {"workspace_id": workspace})["revision"] == edit["revision"]

        reject("rebind", rebind("sleep"), "os_effects::forward -> os_effects::selected -> syscalls::pause")
        for mode, signature in (("stackless", "async () -> I64"), ("stackful", "() -> I64 effects(suspends)"),
                                ("movable", "() -> I64 effects(suspends, movable)")):
            for label, call, edge in (("named", "os_effects::sleep()", "os_effects::sleep"),
                                      ("direct", f'call("{ids["sleep"]}", "{ids["plain"]}")', ids["sleep"])):
                invalid = function("bad", signature, "{ " + call + " }")
                invalid["provided_contract"] = ids["plain"]
                reject(mode + label, invalid, edge + " -> syscalls::pause")
        wrong = function("wrong", "safe () -> I64", "{ unsafe { syscalls::pause() as I64 } }")
        wrong.update(arch="aarch64", os="linux", provided_contract=ids["plain"])
        error = client.call("apply_change_set", apply_request(workspace, edit["revision"], "target", [wrong]),
                            succeeds=False)
        assert error["code"] == "MissingImplementation" and "(aarch64, linux)" in error["message"], error
        assert projection(client, edit) == view
        published = client.call("commit_workspace", scope(edit))
        path = Path(published["package_path"])
        # Independent verification runs carry fresh checkedAt/runId. Compare
        # snapshot IDs across restore, semantic rows across independent commits.
        dumps = {f.name: f.read_bytes() for f in path.glob("*.dump") if f.name != "verification_runs.dump"}
        assert {"versions.dump", "verification_obligations.dump", "functions.dump"} <= dumps.keys()
        runs = sorted((r["obligationHash"], r["status"], r["toolchainDigest"])
                      for r in json.loads((path / "verification_runs.json").read_text()))
        assert runs and all(status == "ASSUMED" for _, status, _ in runs), runs
        print(store, json.loads((path / "versions.json").read_text())[0]["versionHash"], len(runs), flush=True)
    with session(binary, root / "restored", store) as (client, _):
        providers(client)
        restored = client.call("import_package", {"path": published["package_path"]})
        assert restored["snapshot_id"] == published["snapshot_id"]
        imported = consumer(client, restored, ids, view)
        opened = client.call("open_workspace", {"snapshot_id": restored["snapshot_id"]})
        assert projection(client, opened) == view
        changed = client.call("apply_change_set", apply_request(opened["workspace_id"], opened["revision"], "safe", [
            {"op": "set_version", "version": "2", "expected_version": "1"}, rebind("other"),
        ]))
        fresh = projection(client, changed)
        assert fresh["context"] != view["context"]
        for name in ("forward", "worker"):
            assert fresh["functions"][ids[name]]["known_may_mask"] == 1
        assert fresh["functions"][ids["forward"]]["pins"] != rows[ids["forward"]]["pins"]
        return dumps, runs, view, fresh, imported


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        results = [check(Path(sys.argv[1]).resolve(), Path(tmp) / store, store) for store in ("file", "sqlite")]
        assert results[0] == results[1]
