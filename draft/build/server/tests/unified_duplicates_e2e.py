"""ADR-074 through the HTTP MCP client. Pass the unified-conformance binary."""

import argparse
from contextlib import contextmanager
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import TestSession, connect_http, local, scope
from mcp_test_daemon import daemon


@contextmanager
def session(binary, state, store="file", *, shutdown_timeout=10):
    with daemon(binary, "--state-store", store, "--state-dir", state,
                shutdown_timeout=shutdown_timeout) as (url, token):
        with connect_http(url, token=token) as connected:
            yield TestSession(connected, state)


def create(client, name):
    return client.call("create_package", {
        "name": name, "language_version": "2.5.8.1.1", "unified": True,
    })


def proposal(name, body, contract="plain", **target):
    return {"op": "put_function", "id": name, "signature": "() -> I32",
            "canonical_body": body, "provided_contract": local(contract), **target}


def request(workspace, key, *operations):
    return {**scope(workspace), "idempotency_key": key, "operations": [
        {"op": "put_contract", "id": "plain", "rules": []}, *operations,
    ]}


def candidates(result, expected):
    warning, = result["diagnostics"]
    assert warning["code"] == "DuplicateFunctionBody" and warning["severity"] == "warning"
    assert warning["body_hash"] and "reuse" in warning["recommendation"].lower()
    assert "canonical_body" not in json.dumps(warning)
    rows = warning["candidates"]
    assert [row["impl_hash"] for row in rows] == sorted(expected), rows
    for row in rows:
        status = expected[row["impl_hash"]]
        assert row["compatibility"] == status and row["exact_identity"] == (status == "proven")
    return rows


def check_suggested_scope(client, name, declared, widened):
    workspace = create(client, name)
    body = "{ return 7i32; }"
    target = {"arch": "x86_64", "os": "linux"}
    specific = client.call("apply_change_set", request(
        workspace, "specific", proposal("platform", body, **declared),
    ))
    portable = client.call("apply_change_set", request(
        specific, "portable", proposal("portable", body),
    ))
    row, = candidates(portable, {specific["identities"]["platform"]: "not_checked"})
    expected = {"arch": "", "os": "", **declared}
    assert {key: row[key] for key in target} == expected
    api = {"op": "put_interface", "id": "api", "signature": "() -> I32",
           "name": f"{name}.specific", "public_contract": local("plain")}
    bind = {"op": "bind", "interface": local("api"), "implementation": row["impl_hash"],
            "expected_implementation": None}
    error = client.call("apply_change_set", request(
        portable, "widen", api, {**bind, **widened},
    ), succeeds=False)
    assert error["code"] == "ValidationFailed" and "must preserve function" in error["message"]
    current = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    assert current["revision"] == portable["revision"]
    matched = client.call("apply_change_set", request(
        portable, "matching", api, {**bind, **target},
    ))
    assert matched["revision"] == portable["revision"] + 1 and matched["diagnostics"] == []
    tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})["tables"]
    implementation = tables["functions"][row["impl_hash"]]
    assert {key: implementation.get(key, "") for key in target} == expected
    assert client.call("verify_workspace", scope(matched))["report"]["ok"]


def check_stricter_contract(client):
    workspace = create(client, "case_contract")
    body = "{ return 7i32; }"
    initial = client.call("apply_change_set", request(workspace, "initial", proposal("initial", body)))
    strict = client.call("apply_change_set", request(
        initial, "strict",
        {"op": "put_contract", "id": "strict",
         "rules": [{"kind": "ensures", "predicate": "result == 0"}]},
        proposal("strict_copy", body, "strict"),
        {"op": "put_interface", "id": "api", "signature": "() -> I32",
         "name": "case_contract.must_return_zero", "public_contract": local("strict")},
        {"op": "bind", "interface": local("api"), "implementation": local("strict_copy"),
         "expected_implementation": None},
    ))
    identity = initial["identities"]["initial"]
    candidates(strict, {identity: "incompatible"})
    assert strict["identities"]["strict_copy"] != identity
    report = client.call("verify_workspace", scope(strict))["report"]
    assert not report["ok"] and report["report"]["status"] == "REJECTED"
    error = client.call("commit_workspace", scope(strict), succeeds=False)
    assert error["code"] == "VerificationFailed"
    assert not client.call("inspect_spg", {})["packages"]
    current = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    assert current["revision"] == strict["revision"]


def check_direct_scope(client):
    workspace = create(client, "case_direct_scope")
    linux = {"arch": "x86_64", "os": "linux"}
    mac = {"arch": "aarch64", "os": "macos"}
    staged = client.call("apply_change_set", request(
        workspace, "callees",
        {"op": "put_contract", "id": "thirteen",
         "rules": [{"kind": "ensures", "predicate": "result == 13"}]},
        proposal("specific", "{ return 13i32; }", "thirteen", **linux),
        proposal("portable", "{ return 13i32; }", "thirteen"),
    ))
    ids = staged["identities"]
    assert ids["specific"] != ids["portable"]
    candidates(staged, {ids["specific"]: "not_checked"})

    def caller(name, callee, target):
        body = f'{{ return call("{ids[callee]}", "{ids["thirteen"]}"); }}'
        return {**proposal(name, body, **target), "provided_contract": ids["thirteen"]}

    # Even a matching caller must use a binding to reach a restricted function.
    for name, target in (("portable", {}), ("mac", mac), ("linux", linux)):
        batch = request(staged, name, caller("direct", "specific", target))
        error = client.call("apply_change_set", batch, succeeds=False)
        if target == linux:
            assert error["code"] == "ValidationFailed" and "require a binding" in error["message"], error
        else:
            assert error["code"] == "InvalidArguments" and "caller target scope" in error["message"], error

    bind = {"op": "bind", "interface": local("api"), "expected_implementation": None}
    matched = client.call("apply_change_set", request(
        staged, "portable-callee", caller("linux", "portable", linux), caller("mac", "portable", mac),
        {"op": "put_interface", "id": "api", "signature": "() -> I32",
         "name": "case_direct_scope.call", "public_contract": ids["thirteen"]},
        {**bind, "implementation": local("linux"), **linux},
        {**bind, "implementation": local("mac"), **mac},
    ))
    assert matched["revision"] == staged["revision"] + 1
    callers = matched["identities"]
    assert callers["linux"] != callers["mac"]
    candidates(matched, {callers["linux"]: "not_checked"})
    verified = client.call("verify_workspace", scope(matched))
    assert verified["report"]["ok"] and verified["report"]["report"]["status"] == "VERIFIED"
    closures = verified["publication_projection"]["build_closures"]["targets"]
    tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})["tables"]
    runs = {run["obligationHash"] for run in tables["verification_runs"].values()
            if run["status"] == "VERIFIED"}
    calls = [row for row in tables["verification_obligations"].values()
             if row["kind"] == "call_compatibility"]
    assert len(calls) == 2 and len({row["obligationHash"] for row in calls}) == 2
    for name, target in (("linux", linux), ("mac", mac)):
        identity = callers[name]
        function = tables["functions"][identity]
        assert {key: function[key] for key in target} == target
        closure = closures[f'{target["arch"]}-{target["os"]}']
        assert closure["available"]
        assert closure["implementations"] == {"case_direct_scope[candidate]": sorted([identity, ids["portable"]])}
        call, = [row for row in calls if row["callerImplHash"] == identity]
        assert call["calleeImplHash"] == ids["portable"] and call["callerRequiredContractHash"] == ids["thirteen"]
        assert call["obligationHash"] in runs


def exercise(binary, state, store="file"):
    body = "{ let result = 7i32; return result; }"
    same_names = "{let result = (7i32); return (result);}"
    alternate = "{let value = (7i32); return (value);}"
    with session(binary, state, store) as client:
        arch, os = {"arch": "x86_64"}, {"os": "linux"}
        check_suggested_scope(client, "case_scope", {**arch, **os}, {})
        check_suggested_scope(client, "case_arch", arch, os)
        check_suggested_scope(client, "case_os", os, arch)
        check_direct_scope(client)
        check_stricter_contract(client)
        package = create(client, "duplicates")
        batch = request(
            package, "original", proposal("z", alternate), proposal("a", same_names),
            {"op": "put_interface", "id": "api", "name": "duplicates.value",
             "signature": "() -> I32", "public_contract": local("plain")},
            {"op": "bind", "interface": local("api"), "implementation": local("z"),
             "expected_implementation": None},
        )
        staged = client.call("apply_change_set", batch)
        identity = staged["identities"]["z"]
        assert staged["identities"]["a"] == identity
        exact = {identity: "proven"}
        row, = candidates(staged, exact)
        assert "context" not in row
        assert client.call("apply_change_set", batch) == staged
        assert staged["revision"] == 1
        # The existing dependency resolver stages ready ID "a" first. A
        # later-resolved alias cannot rewrite that row, even when its
        # request position precedes "a". Warnings follow proposal order.
        rows = client.call("inspect_spg", {"workspace_id": package["workspace_id"],
                                          "mode": "raw"})["tables"]["functions"]
        assert set(rows) == {identity} and rows[identity]["canonicalBody"] == body

        # A separate workspace cannot see these staged proposals, even
        # when both the body and implementation identities coincide.
        other = create(client, "pending")
        untouched = client.call("apply_change_set", request(other, "same", proposal("f", body)))
        assert untouched["identities"]["f"] == identity and untouched["diagnostics"] == []
        commit = client.call("commit_workspace", scope(staged))

    with session(binary, state, store) as client:
        reopened = create(client, "consumer")
        batch = request(reopened, "after-reopen", proposal("original", same_names))
        first = client.call("apply_change_set", batch)
        row, = candidates(first, exact)
        assert row["context"] == {"package": "duplicates", "interface": "duplicates.value",
                                  "version": commit["version_hash"]}, row
        target = proposal("linux", body, arch="x86_64", os="linux")
        invalid = request(first, "bad", target, proposal("broken", "{ return missing; }"))
        client.call("apply_change_set", invalid, succeeds=False)
        scoped = client.call("apply_change_set", request(first, "target", target))
        candidates(scoped, {identity: "not_checked"})
        linux = scoped["identities"]["linux"]
        assert linux != identity
        strict = client.call("apply_change_set", request(
            scoped, "contract",
            {"op": "put_contract", "id": "strict",
             "rules": [{"kind": "ensures", "predicate": "result == 7"}]},
            proposal("strict_copy", alternate, "strict"),
        ))
        candidates(strict, {identity: "incompatible", linux: "incompatible"})
        changed = strict["identities"]["strict_copy"]
        assert changed not in {identity, linux}
        repeated = request(strict, "fresh", proposal("again", alternate))
        result = client.call("apply_change_set", repeated)
        assert result["identities"]["again"] == identity
        candidates(result, {**exact, linux: "not_checked", changed: "incompatible"})
        assert client.call("apply_change_set", repeated) == result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    args = parser.parse_args()
    with TemporaryDirectory() as directory:
        exercise(args.binary.resolve(), Path(directory), args.state_store)
    print("Unified duplicate discovery passed over MCP, including restart and rollback.")
