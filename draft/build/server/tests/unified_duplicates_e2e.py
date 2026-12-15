"""ADR-074 through the HTTP MCP client. Pass the unified-conformance binary."""

import argparse
from contextlib import contextmanager
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import TestSession, connect_http, local, scope
from mcp_test_daemon import daemon


@contextmanager
def session(binary, state):
    with daemon(binary, "--state-store", "json", "--state-dir", state) as (url, token):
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


def exercise(binary, state):
    body = "{ let result = 7i32; return result; }"
    alternate = "{let value = (7i32); return (value);}"
    with session(binary, state) as client:
        package = create(client, "duplicates")
        batch = request(
            package, "original", proposal("z", body), proposal("a", alternate),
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

        # A separate workspace cannot see these staged proposals, even
        # when both the body and implementation identities coincide.
        other = create(client, "pending")
        untouched = client.call("apply_change_set", request(other, "same", proposal("f", body)))
        assert untouched["identities"]["f"] == identity and untouched["diagnostics"] == []
        commit = client.call("commit_workspace", scope(staged))

    with session(binary, state) as client:
        reopened = create(client, "consumer")
        batch = request(reopened, "after-reopen", proposal("original", alternate))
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
        repeated = request(strict, "fresh", proposal("again", body))
        result = client.call("apply_change_set", repeated)
        assert result["identities"]["again"] == identity
        candidates(result, {**exact, linux: "not_checked", changed: "incompatible"})
        assert client.call("apply_change_set", repeated) == result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    with TemporaryDirectory() as directory:
        exercise(parser.parse_args().binary.resolve(), Path(directory))
    print("Unified duplicate discovery passed over MCP, including restart and rollback.")
