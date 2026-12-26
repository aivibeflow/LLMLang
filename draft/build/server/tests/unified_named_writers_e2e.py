"""Race independently authored presentations through ordinary HTTP MCP and Git."""

import json
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Barrier

from mcp_e2e import connect_http, local, scope
from mcp_test_daemon import daemon
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import digest
from unified_stdlib_byte_sequence_e2e import clean_git_package


NAME = "named_writers"


def tables(client):
    return client.call("inspect_spg", {"package_name": NAME, "mode": "raw"})["tables"]


def stage(client, ws, key, *ops):
    return client.call("apply_change_set", {
        **scope(ws), "idempotency_key": key, "operations": list(ops),
    })


def function(key, signature, body, contract):
    return {"op": "put_function", "id": key, "signature": signature,
            "canonical_body": body, "provided_contract": contract}


def public(key, signature, contract):
    return [
        {"op": "put_interface", "id": key + "_api", "signature": signature,
         "name": NAME + "." + key, "public_contract": contract},
        {"op": "bind", "interface": local(key + "_api"), "implementation": local(key),
         "expected_implementation": None},
    ]


def author(binary, work, variable, trivia=False):
    with session(binary, work / "state") as client:
        ws = stage(client, create(client, NAME), "initial",
                   {"op": "set_version", "version": "1", "expected_version": None},
                   {"op": "put_contract", "id": "plain", "rules": []},
                   {"op": "put_contract", "id": "seven",
                    "rules": [{"kind": "ensures", "predicate": "result == 7"}]},
                   function("proof", "() -> I32", "{ return 7i32; }", local("seven")),
                   *public("proof", "() -> I32", local("seven")),
                   function("leaf", "(value: I32) -> I32",
                            "{ let total = value; return total; }", local("plain")))
        plain, leaf = (ws["identities"][k] for k in ("plain", "leaf"))
        initial = ws["identities"]
        prototype = f'(argument: I32, transform: Callable<(value: I32) -> I32, "{plain}">) -> I32'
        ws = stage(client, ws, "consumer",
                   function("consume", prototype, "{ transform(argument) }", plain))
        consumer = ws["identities"]["consume"]
        expression = (f'call("{consumer}", "{plain}", number, '
                      f'|{variable}| call("{leaf}", "{plain}", {variable}))')
        source = "{ " + expression + " }"
        authored = "{ return  " + expression + "; }" if trivia else source
        signature = "(number: I32) -> I32"
        ws = stage(client, ws, "application", function("run", signature, authored, plain),
                   *public("run", signature, plain))
        cold = verify(client, ws)["cache_stats"]
        warm = verify(client, ws)["cache_stats"]
        package = publish(client, ws)
        for kind in ("generation", "verdicts"):
            assert cold[kind]["misses"] > 0, cold
            for stats in (warm, package["cache_stats"]):
                assert stats[kind]["hits"] > 0 and stats[kind]["misses"] == 0, stats
        rows = tables(client)
        functions = rows["functions"]
        assert len(functions) == 4
        for key, row in functions.items():
            assert row["canonicalTextVersion"] == 1
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            assert key == row["implHash"] == digest("llmlang-implementation/v2", {
                "function_signature_hash": row["functionSignatureHash"],
                "body_hash": row["bodyHash"], "provided_contract_hash": row["providedContractHash"],
            })
        app = ws["identities"]["run"]
        assert functions[app]["canonicalBody"] == source
        assert functions[consumer]["canonicalBody"] == "{ transform(argument) }"
        assert "let total" in functions[leaf]["canonicalBody"]
        path = clean_git_package(work, package)
        assert (path / "functions.dump").read_bytes() == (Path(package["package_path"]) / "functions.dump").read_bytes()
        # A changed body under the same signature, contract and binding
        # cannot use the prior verdict.
        opened = client.call("open_workspace", {"package_name": NAME})
        verify(client, opened)
        alias = source.replace(variable, "incoming")
        replay = stage(client, opened, "rename-closure", function("again", signature, alias, plain))
        assert replay["identities"]["again"] == app
        assert replay["diagnostics"][0]["candidates"][0]["exact_identity"]
        assert client.call("inspect_spg", {"workspace_id": opened["workspace_id"], "mode": "raw"})["tables"]["functions"] == functions
        verify(client, replay)
        bad = stage(client, replay, "wrong-result",
                    function("wrong", "() -> I32", "{ return 8i32; }", initial["seven"]),
                    {"op": "bind", "interface": initial["proof_api"],
                     "implementation": local("wrong"), "expected_implementation": initial["proof"]})
        rejected = client.call("commit_workspace", scope(bad), succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        assert rejected["verification"]["cache_stats"]["verdicts"]["misses"] > 0, rejected
        assert tables(client) == rows
        return path, rows, {k: package[k] for k in ("version_hash", "imports")}, app


def race(binary, state, store, paths, *, current=None):
    gate = Barrier(2, timeout=30)
    with daemon(binary, "--state-store", store, "--state-dir", state) as (url, token):
        def attempt(path):
            with connect_http(url, token=token) as client:
                request = {"path": str(path)}
                if current is not None:
                    request["expected_current"] = current
                gate.wait()
                result = client.call_tool("import_package", request)
                if result.get("isError"):
                    error = result.get("structuredContent") or json.loads(result["content"][0]["text"])
                    assert error["code"] == "Conflict", error
                    if current is not None:
                        assert "immutable named function" in error["message"], error
                    return None
                return result["structuredContent"]

        with ThreadPoolExecutor(max_workers=2) as pool:
            outcomes = list(pool.map(attempt, paths))
    assert outcomes.count(None) == 1, outcomes
    winner = next(i for i, result in enumerate(outcomes) if result is not None)
    return winner, outcomes[winner]


def published_sources(rows):
    # Independent verification runs have their own evidence and timestamps.
    return {name: table for name, table in rows.items()
            if name not in ("verification_runs", "verification_obligations")}


def peer_package(binary, work, variable):
    """Publish a second owner of the same leaf in an independent catalog."""
    with session(binary, work / "state") as client:
        ws = stage(client, create(client, "peer"), "publish-leaf",
                   {"op": "set_version", "version": "1", "expected_version": None},
                   {"op": "put_contract", "id": "plain", "rules": []},
                   function("leaf", "(value: I32) -> I32",
                            f"{{ let {variable} = value; return {variable}; }}", local("plain")),
                   {"op": "put_interface", "id": "api", "signature": "(value: I32) -> I32",
                    "name": "peer.leaf", "public_contract": local("plain")},
                   {"op": "bind", "interface": local("api"), "implementation": local("leaf"),
                    "expected_implementation": None})
        return clean_git_package(work, publish(client, ws)), ws["identities"]["leaf"]


def check(binary, work):
    first, second, trivia = (author(binary, work / str(i), name, i == 2)
                             for i, name in enumerate(("amount", "payload", "amount")))
    assert first[2:] == trivia[2:]
    assert published_sources(first[1]) == published_sources(trivia[1])
    assert (first[0] / "functions.dump").read_bytes() == (trivia[0] / "functions.dump").read_bytes()
    assert first[2:] == second[2:]
    app = first[3]
    assert first[1]["functions"][app]["canonicalBody"] != second[1]["functions"][app]["canonicalBody"]
    expected = json.loads(json.dumps(first[1]))
    expected["functions"][app]["canonicalBody"] = second[1]["functions"][app]["canonicalBody"]
    assert published_sources(expected) == published_sources(second[1])
    same, leaf = peer_package(binary, work / "same", "total")
    changed, alternate = peer_package(binary, work / "changed", "balance")
    assert leaf == alternate and leaf in first[1]["functions"]
    for store in ("file", "sqlite"):
        state = work / store
        winner, imported = race(binary, state, store, [first[0], second[0]])
        path, rows, pins, _ = (first, second)[winner]
        assert all(imported[k] == v for k, v in pins.items())
        loser = (second, first)[winner][0]
        # Both contenders now have exactly the same valid predecessor pins.
        # Only the existing spelling can succeed, regardless of arrival order.
        retained, _ = race(binary, state, store, [loser, path], current=pins)
        assert retained == 1
        with session(binary, state, store) as client:
            assert tables(client) == rows
            ws = client.call("open_workspace", {"package_name": NAME})
            verify(client, ws)
            client.call("import_package", {"path": str(path)})
            conflict = client.call("import_package", {"path": str(loser), "expected_current": pins}, succeeds=False)
            assert conflict["code"] == "Conflict" and app in conflict["message"], conflict
            assert tables(client) == rows
            warm = verify(client, ws)["cache_stats"]
            for kind in ("generation", "verdicts"):
                assert warm[kind]["hits"] > 0 and warm[kind]["misses"] == 0, warm
            # Install a second valid spelling under identical immutable
            # hashes without using the publication transaction. No other
            # table changes, including the verification evidence.
            live = state / "packages" / NAME / "@unified"
            files = ("functions.dump", "functions.index.pb")
            try:
                for file in files:
                    (live / file).write_bytes((loser / file).read_bytes())
                for tool, args in [
                    ("inspect_spg", {"package_name": NAME, "table": "functions", "key": app}),
                    ("verify_workspace", scope(ws)), ("commit_workspace", scope(ws)),
                ]:
                    error = client.call(tool, args, succeeds=False)
                    assert error["code"] == "ValidationFailed" and "differs from the restored catalog" in error["message"], error
            finally:
                for file in files:
                    (live / file).write_bytes((path / file).read_bytes())
            assert tables(client) == rows
            package = publish(client, ws)
            assert package["version_hash"] == pins["version_hash"]
            assert (Path(package["package_path"]) / "functions.dump").read_bytes() == (path / "functions.dump").read_bytes()
        with session(binary, state, store) as client:
            assert published_sources(tables(client)) == published_sources(rows)
            # The peer has its own selected manifest and no predecessor in
            # this catalog. Its differing spelling has no accepted precedence.
            conflict = client.call("import_package", {"path": str(changed)}, succeeds=False)
            assert "conflicting immutable implementation" in conflict["message"], conflict
            assert not (state / "packages" / "peer" / "@unified").exists()
            client.call("import_package", {"path": str(same)})
            assert published_sources(tables(client)) == published_sources(rows)
        with session(binary, state, store) as client:
            peer = client.call("inspect_spg", {"package_name": "peer", "mode": "raw"})["tables"]
            assert peer["functions"][leaf] == tables(client)["functions"][leaf]
        print(store, "preserved exact named publication and rejected competing spelling")


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        check(Path(sys.argv[1]).resolve(), Path(root))
