"""Resolve hosted task submissions through MCP, then replay after File and SQLite restarts."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from atomic_builtins import EDITION, publish
from local_tasks_target import bind, function
from blocking_offload_target import check_effect_reselection, check_submitted_callback_blocking
from mcp_e2e import apply_request, scope
from unified_duplicates_e2e import session


def imported(client, provider, ids):
    workspace = client.call("create_package", {"name": "scheduling_client", "language_version": EDITION})
    wid = workspace["workspace_id"]
    initial = client.call("apply_change_set", apply_request(wid, 0, "imports", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "task_callback", "version": provider["version"], "expected_version": None},
        function("bridge", "(input: I64) -> I64", "{ task_callback::blocking(input) }"), *bind("bridge"),
        function("cooperative", "async () -> I64", "{ task_callback::offloaded().await }"), *bind("cooperative"),
        function("fiber", "() -> I64 effects(suspends)", "{ task_callback::forward(5i64) }"), *bind("fiber"),
    ]))
    pins = initial["identities"]
    refused = []
    for kind, signature, call in [
        ("async", "async () -> I64", "scheduling_client::bridge(23i64)"),
        ("suspending", "() -> I64 effects(suspends)", f'call("{pins["bridge"]}", "{pins["plain"]}", 23i64)'),
    ]:
        bad = function("bad", signature, "{ " + call + " }")
        bad["provided_contract"] = pins["plain"]
        error = client.call("apply_change_set", apply_request(wid, initial["revision"], kind, [bad]), succeeds=False)
        assert "task_callback::blocking -> builtin::thread_join_i64" in error["message"], error
        refused.append(error)
    response = client.call("verify_workspace", scope(initial))
    assert response["report"]["ok"], response["report"]
    scheduling = response["scheduling_projection"]
    rows = scheduling["functions"]
    assert rows[pins["bridge"]]["known_may_mask"] == 17
    assert rows[pins["bridge"]]["inline"] == [["task_callback::blocking", ids["blocking"]]]
    assert rows[pins["bridge"]]["inline_witnesses"]["thread_block"] == {
        "operation": "task_callback::blocking", "distance": 1, "callee_impl_hash": ids["blocking"],
        "origin": {"status": "disallowed", "mask": 16},
    }
    assert "thread_block" not in rows[pins["cooperative"]].get("inline_witnesses", {})
    assert rows[pins["fiber"]]["known_may_mask"] == 0
    assert rows[ids["forward"]]["inline"] == [["task_callback::selected", ids["selected"]]]
    assert rows[pins["cooperative"]]["known_may_mask"] == 6
    assert rows[ids["offloaded"]]["offloaded"] == [["task_callback::blocking", ids["blocking"]]]
    selected = client.call("commit_workspace", scope(initial))
    return {"snapshot": selected["snapshot_id"], "scheduling": scheduling, "refusals": refused}


def exercise(binary, state, store):
    with session(binary, state, store) as client:
        runtime = publish(client.call, host_threads=True, blocking_offload=True, pinned_fiber=True,
                          movable_scope=True, mixed_movable_fiber=True)
        app, report, refusals, scheduling, identities = check_submitted_callback_blocking(client, runtime, extended=True)
        assert len(refusals) == 38, refusals.keys()
        rows = scheduling["functions"]
        assert scheduling["native"] == "UNCHECKED" and scheduling["target"] == "linux-x86_64"
        assert rows[identities["apply"]]["compatibility"] == {"status": "unresolved", "mask": 16}
        main = rows[identities["main"]]
        assert main["intrinsic_allowed_mask"] == 31 and main["compatibility"]["status"] == "satisfied"
        assert identities["forward"] in {p for _, p in main["submitted"]}
        assert identities["forward"] not in {p for _, p in main["inline"]}
        work = rows[identities["offloaded"]]
        assert work["intrinsic_allowed_mask"] == 15 and work["known_may_mask"] == 6
        assert work["forbids"]["thread_block"]["status"] == "satisfied"
        assert work["forbids"]["coroutine_switch"] == {"status": "disallowed", "mask": 6}
        assert work["forbids"]["kernel_entry"] == {"status": "unresolved", "mask": 1}
        assert work["offloaded"] == [["task_callback::blocking", identities["blocking"]]]
        assert rows[identities["blocking"]]["forbids"]["thread_switch"] == {"status": "disallowed", "mask": 16}
        consumer = imported(client, app, identities)
        assert consumer["scheduling"]["context"] != scheduling["context"]
    with session(binary, state, store) as client:
        restored = client.call("open_workspace", {"snapshot_id": consumer["snapshot"]})
        assert client.call("verify_workspace", scope(restored))["scheduling_projection"] == consumer["scheduling"]
        reopened = client.call("open_workspace", {"snapshot_id": app["snapshot_id"]})
        response = client.call("verify_workspace", scope(reopened))
        assert response["scheduling_projection"] == scheduling
        replay = response["report"]
        assert replay["ok"] and replay["report"]["primitive_boundaries"] == report["primitive_boundaries"]
        rebound = check_effect_reselection(client, reopened, identities, scheduling, cleanup=False)
        request = {"snapshot_id": app["snapshot_id"], "target": "linux-x86_64", "optimize": False}
        for optimize in (False, True):
            built = client.call("build_package", {**request, "optimize": optimize})
            assert built["snapshot_id"] == app["snapshot_id"] and built["target"] == request["target"]
            assert built["verification_status"] == "unchecked"
            subprocess.run([built["artifact"]], timeout=15, check=True)
        wrong = client.call("build_package", {**request, "target": "linux-i686"}, succeeds=False)
        assert wrong["code"] == "UnsupportedProfile", wrong
    print(app["snapshot_id"], report["status"], len(report["primitive_boundaries"]), built["verification_status"])
    return {"rebound": rebound, "consumer": consumer, "scheduling": scheduling, "identities": identities,
            "runtime": runtime["snapshot_id"], "application": app["snapshot_id"], "report": report,
            "build": built, "refusals": refusals, "wrong_target": wrong, "exit_status": 0}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = {store: exercise(args.server.resolve(strict=True), Path(tmp) / store, store)
                  for store in ("file", "sqlite")}
        for field in ("application", "report", "refusals", "consumer", "scheduling", "rebound"):
            assert result["file"][field] == result["sqlite"][field], field
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
