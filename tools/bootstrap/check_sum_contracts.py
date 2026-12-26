"""MCP proof of parametric observer contracts and exact closed callers."""

from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import json
import subprocess
from check_sum_calls import (
    VERSION,
    apply,
    scope,
    create,
    io,
    package_tables,
    publish,
    session,
    verify,
    clean_git_package,
    digest,
    hashed,
)
from check_sum_chains import pin, stale_receipts
from unified_size_spelling_e2e import local, public_function

SIG = "<T, E>(item: Result<T,E>, value: I32, other: I32) -> I32"
BODY = "{ match item { Ok(payload) => value, Err(_) => value } }"
CONTRACT = dict(
    io.PLAIN,
    rules=[dict(kind="requires", predicate="value >= 0"), dict(kind="ensures", predicate="result == value")],
)


def evidence(c, states, pubs, checks, inputs):
    return check_edges(
        c,
        states,
        pubs,
        checks,
        inputs,
        [
            ("client", "pick", "relay", "top", ["Option<U8>", "Bool"], [0, 1, 2]),
            ("relay", "top", "relay", "middle", ["T", "U"], [0, 1, 2]),
            ("relay", "middle", "base", "select", ["T", "U"], [0, 1, 2]),
        ],
    )


def check_edges(c, states, pubs, checks, inputs, paths, *, empty=False):
    edges = []
    for owner, name, slot, target, types, positions in paths:
        caller = states[owner][name]
        provider = states[slot][target]
        tables = package_tables(c, owner)
        row = tables["functions"][caller]
        ast = row["semanticBody"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", ast)
        call = ast["body"]["call"]
        assert call["type_arguments"] == types and call["arguments"] == positions
        contract = states[slot]["plain"]
        version = pubs[slot]["version_hash"]
        portable = slot == "base"
        binding = dict(
            target_arch="x86_64",
            target_os="linux",
            binding_arch="" if portable else "x86_64",
            binding_os="" if portable else "linux",
            interface=dict(
                name=slot + "." + target,
                version_hash=version,
                interface_hash=states[slot][target + "_api"],
                required_contract_hash=contract,
            ),
        )
        if owner != slot:
            assert call["reference"]["package_slot"] == slot
            binding["provider_inputs_hash"] = hashed(
                "llmlang-dependent-provider-inputs/v1", version, pubs[slot]["imports"]
            )
        context = {k: inputs[k] for k in ("language_version", "language_component_registry_digest")}
        context.update(
            binding=binding,
            type_arguments=types,
            caller_provided_contract_hash=contract,
            callee_provided_contract_hash=contract,
        )
        ctx = hashed("llmlang-verification-context/v1", context)
        oid = hashed(
            "llmlang-verification-obligation/v1",
            dict(
                kind="call_compatibility",
                caller_impl_hash=caller,
                callee_impl_hash=provider,
                caller_required_contract_hash=contract,
                verification_context_hash=ctx,
            ),
        )
        receipt = tables["verification_obligations"][oid]
        assert receipt["verificationContextHash"] == ctx and receipt["calleeImplHash"] == provider
        edge = dict(
            owner=owner, caller=caller, provider=provider, arguments=types, context=ctx, obligation=oid
        )
        if owner != slot:
            check = next(x for x in checks if x["caller_impl_hash"] == caller)
            proof = check["implementation_proof"].copy()
            if not empty:
                provider_proof = proof.pop("provider_proof")
                assert provider_proof["backend"] == "Boogie" and provider_proof["tools"]
                edge["provider_query"] = provider_proof["query_hash"]
            assert proof == dict(
                backend="parametric_sum", provider=provider, type_arguments=types, obligation_hash=oid
            )
            expected = "identical_empty_contract" if empty else "identical_exact_contract"
            assert check["refinement_proof"] == expected and check["status"] == "VERIFIED"
            edge["dependency_context"] = check["verification_context_hash"]
        edges.append(edge)
    assert all(x["status"] == "VERIFIED" and not x["assumptions"] for x in checks)
    assert len(checks) == sum(owner != slot for owner, _, slot, *_ in paths)
    return edges


CLOSED = "(item: Result<Option<U8>,Bool>, value: I32, other: I32) -> I32"
CALL = "{ relay::top::<Option<U8>, Bool>(item, value, other) }"


def rejected(c, ws):
    r = c.call("verify_workspace", scope(ws))["report"]
    assert not r["ok"] and r["report"]["status"] == "REJECTED", r
    assert c.call("commit_workspace", scope(ws), succeeds=False)["code"] == "VerificationFailed"
    cases = [x for ch in r["report"]["checks"] for x in ch.get("body_counterexamples", [])]
    assert len(cases) == 1 and cases[0]["status"] in ("confirmed-source", "confirmed-contract"), r
    return cases[0]


def negatives(c):
    # An empty implementation contract cannot silently justify a stronger
    # interface even when the body obligations themselves all succeed.
    ops = public_function("badpub", "check", SIG, BODY)
    ops[1]["public_contract"] = local("false_public")
    public = dict(io.PLAIN, id="false_public", rules=[dict(kind="ensures", predicate="result == other")])
    ws = apply(c, create(c, "badpub"), "make", [VERSION, io.PLAIN, public, *ops])
    report = c.call("verify_workspace", scope(ws))["report"]
    assert not report["ok"] and report["report"]["status"] == "REJECTED", report
    rows = report["report"]["checks"]
    assert all(row["body"] == "verified" for row in rows)
    assert any(row["refinement"] == "error" for row in rows), rows
    assert c.call("commit_workspace", scope(ws), succeeds=False)["code"] == "VerificationFailed"

    for i, pred in enumerate(["item", "sum_tag_0", "result == value"]):
        name = "bad" + str(i)
        contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=pred)])
        ops = public_function(name, "select", SIG, BODY.replace("Err(_) => value", "Err(_) => other"))
        ws = apply(c, create(c, name), "leaf", [VERSION, contract, *ops], succeeds=i == 2)
        if i < 2:
            assert "unbound contract operand" in ws["message"]
            continue
        case = rejected(c, ws)
        assert (
            case["kind"] == "body-postcondition"
            and not case["arguments"]["sum_tag_0"]
            and case["status"] == "confirmed-source"
        )


def witness(c, work, store, pub):
    built = io.build(c, pub, store == "sqlite")
    sym = built["exports"]["client.pick"]
    assert built["verification_status"] == "unchecked"
    program = "fn main() {"
    for value in ["Ok(Some(2))", "Ok(None)", "Err(false)"]:
        program += f"assert_eq!(restored::{sym}({value}, 37,-1),37);"
    subprocess.run(
        [io.compile_witness(work, built, "O3" if store == "sqlite" else "O0", "observer", program + "}")],
        check=True,
        timeout=30,
    )
    return built["build_inputs"]


def boolean_case(c, work, store):
    sig = "<Item>(item: Option<Item>, flag: Bool) -> Bool"
    src = "{ match item { Some(payload) => flag, None => flag } }"
    leaf = public_function("bits", "read", sig, src)
    rules = dict(io.PLAIN, rules=[dict(kind="ensures", predicate="result == flag")])
    ws = apply(c, create(c, "bits"), "bool", [VERSION, rules, *leaf])
    verify(c, ws)
    published = publish(c, ws)
    start = apply(c, create(c, "uses"), "pin", [VERSION, rules, pin(published), leaf[1]])
    ids = []
    for name, kind in (("wide", "Result<U8,I32>"), ("small", "U8")):
        ops = io.linux_function(
            "uses",
            name,
            f"(item: Option<{kind}>, flag: Bool) -> Bool",
            "{ bits::read::<" + kind + ">(item, flag) }",
        )
        start = apply(c, start, name, [rules, *ops])
        ids.append(start["identities"][name])
    proof = verify(c, start)
    checks = proof["dependency_upgrade"]["checks"]
    assert {x["caller_impl_hash"] for x in checks} == set(ids)
    assert len({x["implementation_proof"]["obligation_hash"] for x in checks}) == 2
    assert len({x["implementation_proof"]["provider_proof"]["query_hash"] for x in checks}) == 1
    pub = publish(c, start)
    built = io.build(c, pub, store == "sqlite")
    assert built["verification_status"] == "unchecked"
    symbols = built["exports"]
    body = "fn main() {"
    for name, item in (("wide", "Some(Err(-1))"), ("small", "Some(2)")):
        symbol = symbols["uses." + name]
        body += f"assert!(restored::{symbol}({item},true)); assert!(!restored::{symbol}(None,false));"
    subprocess.run(
        [io.compile_witness(work, built, "O3" if store == "sqlite" else "O0", "bits", body + "}")],
        check=True,
        timeout=30,
    )
    return sorted(x["implementation_proof"]["obligation_hash"] for x in checks)


def run(server, work, store):
    pubs = {}
    states = {}

    def finish(name, ws):
        proof = verify(c, ws)
        assert proof["report"]["report"]["status"] == "VERIFIED"
        states[name] = {**states.get(name, {}), **ws["identities"]}
        pubs[name] = publish(c, ws)
        print(store, name, pubs[name]["version_hash"], flush=True)
        return proof.get("dependency_upgrade", {}).get("checks", [])

    mid = io.linux_function("relay", "middle", SIG, "{ base::select::<T, E>(item, value, other) }")
    top = io.linux_function("relay", "top", SIG, "{ relay::middle::<T, E>(item, value, other) }")

    def client(before):
        start = apply(c, create(c, "client"), "pin", [VERSION, CONTRACT, pin(pubs["relay"]), top[1]])
        if before:
            for i, args in enumerate(["", "::<Bool, Option<U8>>", "::<Option<U8>>"]):
                bad = io.linux_function("client", "pick", CLOSED, CALL.replace("::<Option<U8>, Bool>", args))
                err = apply(c, start, "bad" + str(i), [CONTRACT, *bad], succeeds=False)
                assert err["code"] in ("InvalidArguments", "ValidationFailed"), err
        call = io.linux_function("client", "pick", CLOSED, CALL)
        return finish("client", apply(c, start, "pick", [CONTRACT, *call]))

    with session(server, work / "author", store) as c:
        bool_keys = boolean_case(c, work, store)
        negatives(c)
        ops = public_function("base", "select", SIG, BODY)
        finish("base", apply(c, create(c, "base"), "leaf", [VERSION, CONTRACT, *ops]))
        guard = dict(io.PLAIN, rules=CONTRACT["rules"][:1])
        guarded = public_function("guarded", "select", SIG, BODY)
        ws = apply(c, create(c, "guarded"), "leaf", [VERSION, guard, *guarded])
        verify(c, ws)
        public = publish(c, ws)
        bad = io.linux_function("wrong", "swap", SIG, "{ guarded::select::<T,E>(item, other, value) }")
        ws = apply(c, create(c, "wrong"), "pin", [VERSION, guard, pin(public), guarded[1]])
        case = rejected(c, apply(c, ws, "swap", [guard, *bad]))
        assert case["kind"] == "callee-precondition" and case["status"] == "confirmed-contract"
        assert case["invalid_call"]["arguments"]["value"] == case["arguments"]["other"] < 0
        start = apply(c, create(c, "relay"), "import", [VERSION, CONTRACT, pin(pubs["base"]), ops[1]])
        stage = apply(c, start, "mid", [CONTRACT, *mid])
        states["relay"] = stage["identities"]
        finish("relay", apply(c, stage, "top", [CONTRACT, *top]))
        checks = client(True)
        old = witness(c, work, store, pubs["client"])
        first = evidence(c, states, pubs, checks, old)
        original = {n: clean_git_package(work / ("old_" + n), pub) for n, pub in pubs.items()}
        prior = dict(pubs)
    with session(server, work / "replace", store) as c:
        for name in ("base", "relay"):
            c.call("import_package", {"path": str(original[name])})
        change = public_function("base", "select", SIG, "{ value }")
        change[2]["expected_implementation"] = states["base"]["select"]

        def update(name, ops):
            ws = c.call("open_workspace", {"package_name": name})
            finish(name, apply(c, ws, "update", [CONTRACT, *ops]))

        update("base", change)
        update("relay", [pin(pubs["base"]), mid[0], top[0]])
        checks = client(False)
        current = {n: clean_git_package(work / ("new_" + n), pub) for n, pub in pubs.items()}
    with session(server, work / "reopen", store) as c:
        for name, path in current.items():
            pub = c.call("import_package", {"path": str(path)})
            assert pub["version_hash"] == pubs[name]["version_hash"]
        new = witness(c, work, store, pubs["client"])
        second = evidence(c, states, pubs, checks, new)
        assert new != old
        stale = c.call(
            "build_package",
            dict(
                package_name="client",
                target="linux-x86_64",
                expected_version_hash=pubs["client"]["version_hash"],
                expected_imports=pubs["client"]["imports"],
                expected_build_inputs=old,
                optimize=store == "sqlite",
            ),
            succeeds=False,
        )
        assert stale["code"] == "MissingDependency", stale
        for i in (0, 2):
            assert first[i]["caller"] == second[i]["caller"]
            for field in ("dependency_context", "obligation"):
                assert first[i][field] != second[i][field]
        assert first[1] == second[1]
        assert first[2]["provider_query"] != second[2]["provider_query"]
    for owner in ("relay", "client"):
        stale_receipts(server, work, store, original, current, owner, include_runs=True)
    return dict(
        boolean_obligations=bool_keys,
        before=first,
        after=second,
        versions={n: [prior[n]["version_hash"], v["version_hash"]] for n, v in pubs.items()},
    )


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        results = [run(Path(sys.argv[1]).resolve(), Path(d) / store, store) for store in ("file", "sqlite")]
        assert results[0] == results[1]
        ledger = Path(__file__).resolve().parents[2] / "draft/reports/implementation-046-contracts.json"
        assert results[0] == json.loads(ledger.read_text()), results[0]
        print("Both stores matched the contract and replacement ledger")
