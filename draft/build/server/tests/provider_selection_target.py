"""Development test through the real HTTP endpoint. No registered schedules."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import server, shutdown_suite_daemons, scope, local, apply_request


def exercise(c):
    tool, = [t for t in c.request("tools/list")["tools"] if t["name"] == "commit_workspace"]
    assert "provider_selection" in tool["inputSchema"]["properties"]
    w = c.call("create_package", dict(name="guard_dev", language_version="2.5.8.1.1"))
    ops = [dict(op="set_version", version="1", expected_version=None)]
    for key, n in [("first", 8), ("other", 9)]:
        ops += [dict(op="put_contract", id=key+"_spec",
                     rules=[dict(kind="ensures", predicate=f"result == {n}")]),
                dict(op="put_function", id=key, signature="() -> I32",
                     canonical_body=f"{{ return {n}i32; }}", provided_contract=local(key+"_spec"))]
    ops += [dict(op="put_contract", id="spec", rules=[dict(kind="ensures", predicate="result >= 7")]),
            dict(op="put_interface", id="api", name="guard_dev.value", public_contract=local("spec")),
            dict(op="bind", interface=local("api"), implementation=local("first"), expected_implementation=None)]
    base = c.call("apply_change_set", apply_request(w["workspace_id"], 0, "initial", ops))
    ids = base["identities"]
    snapshot = c.call("commit_workspace", scope(base))["snapshot_id"]
    pin = dict(policy="fresh", target="linux-x86_64", interface_name="guard_dev.value",
               base_snapshot=snapshot, base_impl_hash=ids["first"], base_contract_hash=ids["spec"],
               interface_hash=ids["api"], contract_hash=ids["spec"])
    for n, policy in enumerate(["fresh", "retained", "candidate"], 2):
        draft = c.call("open_workspace", {"snapshot_id": snapshot})
        selected = ids["other"] if policy == "fresh" else ids["first"]
        edit = [dict(op="set_version", version=str(n), expected_version="1"),
                dict(op="bind", arch="x86_64", os="linux", interface=ids["api"],
                     implementation=selected, expected_implementation=None)]
        current = c.call("apply_change_set", apply_request(draft["workspace_id"], 0, "change", edit))
        def submit(work, guard, success=False):
            return c.call("commit_workspace", dict(scope(work), provider_selection=guard), succeeds=success)
        assert submit(draft, pin)["code"] == "StaleRevision"
        for key in ("base_snapshot", "base_impl_hash", "base_contract_hash", "interface_hash",
                    "interface_name", "contract_hash"):
            assert submit(current, {**pin, key: "0"*64})["code"] == "Conflict"
        for malformed in (None, {}, dict(pin, policy="other"), dict(pin, target="invalid"), dict(pin, extra=1)):
            assert submit(current, malformed)["code"] == "InvalidArguments"
        if policy == "fresh":
            for strict in ("candidate", "retained"):
                assert submit(current, dict(pin, policy=strict))["code"] == "Conflict"
        guard = dict(pin, policy=policy)
        result = submit(current, guard, True)
        receipt = result["provider_selection"]
        assert receipt["request"] == guard and receipt["impl_hash"] == selected
        assert (receipt["arch"], receipt["os"]) == ("x86_64", "linux")
        assert submit(current, guard)["code"] == "Conflict"
        print(policy, result["version"], selected)


if __name__ == "__main__":
    with TemporaryDirectory() as d:
        try:
            with server(Path(sys.argv[1]).resolve(), Path(d)/"dev", timeout=160) as session:
                exercise(session)
        finally:
            shutdown_suite_daemons()
