"""ADR-074 workspace reuse versus independent publications through HTTP MCP."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys

from bootstrap_decimal_reference import arithmetic, binding, local as let, return_value
from mcp_e2e import scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import candidates, create, request, session
from unified_size_spelling_e2e import apply, digest, function, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

PACKAGE = "inventory"
SIG = "(available: I64, reserved: I64) -> I64"
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}


def source(name, trivia=False):
    if trivia:
        return f"""{{ // Stock after reservations
          let {name} = ((available) - reserved);
          return ({name}); }}"""
    return f"{{ let {name} = available - reserved; return {name}; }}"


def expected(ty="i64", op="subtract", left=0, right=1, result=2):
    value = arithmetic(op, binding(left), binding(right))
    return {"encoding_version": 1, "body": {
        "parameters": [ty, ty], "result": ty,
        "statements": [let(2, ty, value), return_value(binding(result))],
    }}


def check(row, identity, ast):
    assert row["canonicalTextVersion"] == 1 and row["semanticBody"] == ast, row
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", ast)
    preimage = {"function_signature_hash": row["functionSignatureHash"],
                "provided_contract_hash": row["providedContractHash"], "body_hash": row["bodyHash"]}
    if row["arch"] or row["os"]:
        preimage.update(arch=row["arch"], os=row["os"])
    assert row["implHash"] == identity == digest("llmlang-implementation/v2", preimage)


def inspect(client, **address):
    return client.call("inspect_spg", {**address, "mode": "raw"})["tables"]["functions"]


def controls(client, ws, identity):
    address = {"workspace_id": ws["workspace_id"]}
    first = inspect(client, **address)
    body = source("net")
    proposals = {
        "operator": (SIG, body.replace(" - ", " + "), expected(op="add")),
        "order": (SIG, body.replace("available - reserved", "reserved - available"), expected(left=1, right=0)),
        "binding": (SIG, body.replace("return net", "return reserved"), expected(result=1)),
        "width": (SIG.replace("I64", "I32"), body, expected(ty="i32")),
        "parameter": (SIG.replace("available", "stock"), body.replace("available", "stock"), expected()),
    }
    contract = first[identity]["providedContractHash"]
    stale = "00" * 32
    for label, bad in [
        ("missing", f'{{ return call("{identity}", available, reserved); }}'),
        ("forged-callee", f'{{ return call("{stale}", "{contract}", available, reserved); }}'),
        ("forged-contract", f'{{ return call("{identity}", "{stale}", available, reserved); }}'),
        ("unknown", {"encoding_version": 99, "body": expected()["body"]}),
        ("semantic", expected()),
        ("capture", body.replace("return net", "return absent")),
    ]:
        error = apply(client, ws, label, [PLAIN, function("bad", SIG, bad)], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed", "MissingDependency"), error
        assert client.call("inspect_workspace", address)["revision"] == ws["revision"]
        assert inspect(client, **address) == first
    batch = request(ws, "distinctions", *(function(k, sig, text) for k, (sig, text, _) in proposals.items()))
    changed = client.call("apply_change_set", batch)
    rows = inspect(client, **address)
    candidates(changed, {identity: "incompatible"})
    for name, (_, _, ast) in proposals.items():
        key = changed["identities"][name]
        assert key != identity
        check(rows[key], key, ast)
    assert len(rows) == 1 + len(proposals)
    assert len({row["bodyHash"] for row in rows.values()}) == len(proposals)
    verify(client, changed)
    # A direct call retains the exact target even if a second function
    # has an identical signature. Argument order is part of the projection.
    operator = changed["identities"]["operator"]
    calls = [("base", identity, 0), ("swap", identity, 1), ("other", operator, 0)]

    def caller(key, pin, left, name):
        args = ("available, reserved", "reserved, available")[left]
        return function(key, SIG, f'{{ let {name} = call("{pin}", "{contract}", {args}); return {name}; }}')

    invoked = apply(client, changed, "calls", [PLAIN, *(caller(*c, "remaining") for c in calls)])
    functions = inspect(client, **address)
    keys = invoked["identities"]
    assert len({keys[key] for key, _, _ in calls}) == 3
    for key, pin, left in calls:
        ref = {"impl_hash": pin, "required_contract_hash": contract}
        sig = {"parameters": ["i64", "i64"], "result": "i64"}
        ast = expected()
        ast["body"]["statements"][0]["initializer"] = dict(
            kind="direct_call", reference=ref, signature=sig, arguments=[binding(left), binding(1-left)])
        check(functions[keys[key]], keys[key], ast)
        assert functions[keys[key]]["scalarReferences"] == [dict(kind="direct", reference=ref, signature=sig)]
    reused = apply(client, invoked, "renamed-call", [PLAIN, caller(*calls[0], "quantity")])
    candidates(reused, {keys["base"]: "proven"})
    assert inspect(client, **address) == functions
    verify(client, reused)
    parameter = changed["identities"]["parameter"]
    scoped = dict(function("linux", SIG, body), arch="x86_64", os="linux")
    pinned = apply(client, reused, "target", [PLAIN, scoped])
    candidates(pinned, {identity: "not_checked", parameter: "incompatible"})
    linux = pinned["identities"]["linux"]
    guarantee = dict(PLAIN, rules=[dict(kind="ensures", predicate="result == available - reserved")])
    stronger = apply(client, pinned, "contract", [guarantee, function("strict", SIG, body)])
    candidates(stronger, {key: "incompatible" for key in (identity, parameter, linux)})
    strict = stronger["identities"]["strict"]
    rows = inspect(client, **address)
    assert len({identity, linux, strict, parameter}) == 4
    for key in (linux, strict):
        check(rows[key], key, expected())
    assert rows[strict]["providedContractHash"] != contract == rows[linux]["providedContractHash"]
    assert (rows[linux]["arch"], rows[linux]["os"]) == ("x86_64", "linux")
    # An unconditional result equation omits the checked overflow outcome.
    # Discovering the same body under a plain contract cannot prove it.
    report = client.call("verify_workspace", scope(stronger))["report"]
    assert not report["ok"] and report["code"] == "VerificationFailed", report
    assert any(counter["observed_outcome"]["error"] == "ArithmeticOverflow"
               for check_row in report["report"]["checks"]
               for counter in check_row.get("body_counterexamples", [])), report
    error = client.call("commit_workspace", scope(stronger), succeeds=False)
    assert error["code"] == "VerificationFailed", error
    assert inspect(client, package_name=PACKAGE) == first


def author(binary, work, store, name, alias, reverse):
    with session(binary, work / "state", store) as client:
        ws = create(client, PACKAGE)
        edits = public_function(PACKAGE, "remaining", SIG, source(name, reverse))
        if reverse:
            edits.reverse()
        initial = apply(client, ws, "initial", [
            {"op": "set_version", "version": "1", "expected_version": None}, *edits, PLAIN])
        identity = initial["identities"]["remaining"]
        address = {"workspace_id": ws["workspace_id"]}
        rows = inspect(client, **address)
        assert set(rows) == {identity}
        check(rows[identity], identity, expected())
        assert rows[identity]["canonicalBody"] == f"{{ let {name} = (available - reserved); return {name}; }}"
        verify(client, initial)
        again = request(initial, "reuse", function("other", SIG, source(alias, not reverse)))
        result = client.call("apply_change_set", again)
        assert result["identities"]["other"] == identity
        candidates(result, {identity: "proven"})
        assert client.call("apply_change_set", again) == result
        assert inspect(client, **address) == rows
        verify(client, result)
        publication = publish(client, result)
        assert inspect(client, package_name=PACKAGE) == rows
        path = clean_git_package(work, publication)
    return path, rows, {k: publication[k] for k in ("version_hash", "imports")}


def exercise(binary, root):
    versions = [author(binary, root / str(i), store, name, alias, reverse)
                for i, (store, name, alias, reverse) in enumerate([
                    ("file", "balance", "surplus", False),
                    ("sqlite", "surplus", "balance", True),
                    ("sqlite", "balance", "surplus", True)])]
    assert versions[0][1:] == versions[2][1:]
    dumps = [(path / "functions.dump").read_bytes() for path, _, _ in versions]
    assert dumps[0] == dumps[2] and dumps[0] != dumps[1]
    assert versions[0][2] == versions[1][2]
    for i, store in enumerate(("sqlite", "file")):
        path, rows, pins = versions[i]
        identity, = rows
        state = root / store
        with session(binary, state, store) as client:
            for _ in range(2):
                restored = client.call("import_package", {"path": str(path)})
                assert all(restored[k] == v for k, v in pins.items())
            error = client.call("import_package", {"path": str(versions[1-i][0]),
                                                   "expected_current": pins}, succeeds=False)
            assert error["code"] == "Conflict" and identity in error["message"], error
            assert inspect(client, package_name=PACKAGE) == rows
        with session(binary, state, store) as client:
            opened = client.call("open_workspace", {"package_name": PACKAGE})
            alias = apply(client, opened, "again", [PLAIN, function("new", SIG, source("uncommitted"))])
            candidate, = candidates(alias, {identity: "proven"})
            assert candidate["context"] == {"package": PACKAGE, "version": "1",
                                            "interface": PACKAGE + ".remaining"}
            verify(client, alias)
            saved = publish(client, alias)
            assert (Path(saved["package_path"]) / "functions.dump").read_bytes() == dumps[i]
            # A different package has no retained workspace spelling.
            peer = create(client, "unrelated")
            rejected = apply(client, peer, "competing", [PLAIN, function("new", SIG, source("other"))], succeeds=False)
            assert "conflicting immutable implementation" in rejected["message"], rejected
            assert inspect(client, package_name=PACKAGE) == rows
            assert not inspect(client, workspace_id=peer["workspace_id"])
            controls(client, client.call("open_workspace", {"package_name": PACKAGE}), identity)
            print(store, identity, rows[identity]["bodyHash"], pins["version_hash"])


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    with TemporaryDirectory() as work:
        exercise(Path(sys.argv[1]).resolve(), Path(work))
