"""Finite ADR-074 oracle for admitted scalar statements, sequences and exact calls."""

from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from mcp_e2e import local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import candidates, create, session
from unified_local_identity_e2e import check, inspect
from unified_mutable_scalars_e2e import rule
from unified_size_spelling_e2e import apply, function, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

PROVIDER, OWNER = "ordering", "paired"
SIG = "(left: U8, right: U8) -> U8"
FIRST = "result == left"
SECOND = "result == right"
MIN = "(left < right and result == left) or (left >= right and result == right)"
MAX = "(left < right and result == right) or (left >= right and result == left)"


def digest(obj):
    return sha256(json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def binding(i):
    return dict(kind="binding", id=i)


def literal(n, ty="u8"):
    return dict(kind="integer", ty=ty, value=str(n))


def output(value):
    return dict(kind="return", value=value)


def var(i, expr, ty="u8"):
    return dict(kind="let", id=i, ty=ty, initializer=expr)


def branch(condition, yes, no):
    return dict(kind="if", condition=condition, then_branch=yes, else_branch=no)


def body(*statements):
    return dict(
        encoding_version=1, body=dict(parameters=["u8", "u8"], result="u8", statements=list(statements))
    )


def examples(ids, alt):
    # The expected trees below use lexical slots, never IDs inferred from a response.
    # Only linked identities come from the selected provider and local helper rows.
    a, b = ("original", "inside") if alt else ("chosen", "chosen")
    pair = "samples" if alt else "cells"
    x, y = binding(0), binding(1)
    less = dict(kind="compare", operator="less", left=x, right=y)
    for flip in range(2):
        one, two = (y, x) if flip else (x, y)
        first, second = ("right", "left") if flip else ("left", "right")
        order = SECOND if flip else FIRST
        # Branch-local binding and an outer binding of the same name in one spelling.
        yield "shadow" + str(
            flip
        ), f"let {a}=left; if left < right {{ let {b}={first}; return {b}; }} return {a};", (
            order if not flip else MAX
        ), body(
            var(2, x), branch(less, [var(3, one), output(binding(3))], []), output(binding(2))
        )
        yield "arms" + str(flip), f"if left<right {{ return {first}; }} else {{ return {second}; }}", (
            MAX if flip else MIN
        ), body(branch(less, [output(one)], [output(two)]))
        # The same result function as arms, with an explicit value join and user binding.
        temp = 2**31

        def join(v):
            return dict(var(temp, v), kind="temp_let")

        yield "choice" + str(flip), f"let {a}=if left<right {{ {first} }} else {{ {second} }};return {a};", (
            MAX if flip else MIN
        ), body(branch(less, [join(one)], [join(two)]), var(2, binding(temp)), output(binding(2)))
        yield "writes" + str(flip), f"let mut {a}=left; {a}={first}; {a}={second}; return {a};", (
            FIRST if flip else SECOND
        ), body(
            var(2, x),
            *(dict(kind="assign", place=dict(kind="local", id=2), value=v) for v in (one, two)),
            output(binding(2)),
        )
        # Direct terminal split and a single nested value join in its else arm.
        # Two independent spellings and two distinct literal choices.
        n = 7 + flip
        guard = dict(kind="compare", operator="equal", left=x, right=y)
        nested = f"if left == right {{ {n}u8 }} else {{ left }}"
        rest = f"{{ ({nested}) }}" if alt else nested
        yield "terminal" + str(
            flip
        ), f"return if left < right {{ right }} else {rest};", f"(left == right and result == {n}) or (left < right and result == right) or (left > right and result == left)", body(
            branch(less, [output(y)], [branch(guard, [join(literal(n))], [join(x)]), output(binding(temp))])
        )
        # RHS sees the outer scope before introducing the inner binder.
        rhs = a if not flip else "right"
        yield "capture" + str(
            flip
        ), f"let {a}=left; if left < right {{ let {b}={rhs}; return {b}; }} return right;", (
            SECOND if flip else MIN
        ), body(
            var(2, x),
            branch(less, [var(3, binding(2) if not flip else y), output(binding(3))], []),
            output(y),
        )
        yield "literal" + str(flip), f"let {a}={n}u8;return {a};", f"result == {n}", body(
            var(2, literal(n)), output(binding(2))
        )
        for slot in range(2):
            array = dict(kind="array_literal", elements=[one, two], length=2)
            index = literal(slot, "usize")
            yield f"array{flip}{slot}", f"let {pair}=[{first},{second}];return {pair}[{slot}usize];", (
                SECOND if flip ^ slot else FIRST
            ), body(var(2, array, "[U8; 2]"), output(dict(kind="index", base=binding(2), index=index)))
            yield f"store{flip}{slot}", f"let mut {pair}=[{first},{second}];{pair}[{slot}usize]=left;return {pair}[{slot}usize];", FIRST, body(
                var(2, array, "[U8; 2]"),
                dict(kind="assign", place=dict(kind="element", base=binding(2), index=index), value=x),
                output(dict(kind="index", base=binding(2), index=index)),
            )
        for target in ("direct", "alternate", "selected"):
            if target == "selected":
                ref = dict(
                    package_slot=PROVIDER,
                    qualified_interface=PROVIDER + ".first",
                    required_interface_hash=ids["required"],
                    required_contract_hash=ids["contract"],
                    function_signature_hash=ids["signature"],
                )
                call = f"{PROVIDER}::first({first},{second})"
                kind = "package_call"
            else:
                ref = dict(impl_hash=ids[target], required_contract_hash=ids["contract"])
                call = f'call("{ids[target]}","{ids["contract"]}",{first},{second})'
                kind = "direct_call"
            method = dict(
                kind=kind,
                reference=ref,
                signature=dict(parameters=["u8", "u8"], result="u8"),
                arguments=[one, two],
            )
            yield target + str(flip), f"let {a}={call};return {a};", order, body(
                var(2, method), output(binding(2))
            )


def public(package, key, source, contract):
    ops = public_function(package, key, SIG, source)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = contract
    return ops


def setup(c, replacement):
    leaf = (
        "{ let retained=left;return retained; }"
        if not replacement
        else "{ let prior=left;let retained=prior;return retained; }"
    )
    ws = apply(
        c,
        create(c, PROVIDER),
        "provider",
        [rule("contract", FIRST), *public(PROVIDER, "first", leaf, local("contract"))],
    )
    pins = ws["identities"]
    assert verify(c, ws)["report"]["report"]["status"] == "VERIFIED"
    provider = publish(c, ws)
    sig = inspect(c, package_name=PROVIDER)[pins["first"]]["functionSignatureHash"]
    ws = apply(
        c,
        create(c, OWNER),
        "helpers",
        [
            rule("contract", FIRST),
            dict(op="put_import", library=PROVIDER, type="native_package", version=provider["version_hash"]),
            dict(
                op="put_interface",
                id="required",
                signature=SIG,
                name=PROVIDER + ".first",
                public_contract=local("contract"),
            ),
            dict(function("direct", SIG, "{ return left; }"), provided_contract=local("contract")),
            dict(
                function("alternate", SIG, "{ let kept = right; return left; }"),
                provided_contract=local("contract"),
            ),
        ],
    )
    assert ws["identities"]["required"] == pins["first_api"]
    return ws, provider, dict(ws["identities"], signature=sig, provider=pins["first"])


def grouped(text):
    return "{ /* bogus::call(left) */\n" + text.replace("left", "((left))").replace("right", "(right)") + " }"


def author(c, alt, replacement, trivia, printed=None):
    ws, provider, ids = setup(c, replacement)
    cases = list(examples(ids, alt))
    rules = {claim: "rule" + str(i) for i, claim in enumerate(sorted({v[2] for v in cases}))}
    ws = apply(c, ws, "contracts", [rule(key, pred) for pred, key in rules.items()])
    contracts = ws["identities"]
    ops = []
    for k, text, claim, _ in cases:
        source = grouped(text) if trivia else "{ " + text + " }"
        if printed is not None:
            source = printed[k]
        elif alt:
            source = (
                "{ /* if call positive::pass */\n" + text.replace("return ", "return /* result */ ") + "\n}"
            )
        ops += public(OWNER, k, source, contracts[rules[claim]])
    ws = apply(c, ws, "pairs", ops)
    pins = ws["identities"]
    rows = inspect(c, workspace_id=ws["workspace_id"])
    assert len({rows[pins[k]]["bodyHash"] for k, *_ in cases}) == len(cases) == 28
    for k, _, _, ast in cases:
        check(rows[pins[k]], pins[k], ast)
    result = verify(c, ws)
    assert result["report"]["report"]["status"] == "VERIFIED"
    pub = publish(c, ws)
    return [provider, pub], rows, {k: pins[k] for k, *_ in cases}, ids, result, cases


def receipts(v, pins, ids, version):
    report = v["report"]["report"]
    assert report["status"] == "VERIFIED"
    calls = sorted(
        (r["caller_impl_hash"], r["callee_impl_hash"], r["required_contract_hash"]) for r in report["calls"]
    )
    assert calls == sorted(
        (pins[k + str(i)], ids[k], ids["contract"]) for k in ("direct", "alternate") for i in range(2)
    )
    contexts = {}
    for r in v["dependency_upgrade"]["checks"]:
        assert r["status"] == "VERIFIED" and not r["assumptions"]
        assert r["candidate_version"] == version and r["impl_hash"] == ids["provider"]
        assert r["required_contract_hash"] == r["provided_contract_hash"] == ids["contract"]
        assert r["candidate_interface_hash"] == r["required_interface_hash"] == ids["required"]
        assert r["call_site"] == "/canonical_body/body/statements/0/initializer"
        caller = r["caller_impl_hash"]
        assert caller in (pins["selected0"], pins["selected1"])
        key = (caller, r["target"]["arch"], r["target"]["os"])
        assert key not in contexts
        contexts[key] = r["verification_context_hash"]
    assert len(contexts) == len(set(contexts.values())) == 28
    return dict(query=report["boogie_source_sha256"], contexts=sorted(contexts.items()), direct=calls)


def replay(c, rows, pins, ids, cases):
    ws = c.call("open_workspace", dict(package_name=OWNER))

    def op(k, text, signature=SIG):
        return dict(function(k, signature, text), provided_contract=rows[pins[k]]["providedContractHash"])

    printed = {key: rows[pin]["canonicalBody"] for key, pin in pins.items()}
    for i, edits in enumerate(
        [
            [op(k, text) for k, text in printed.items()],
            [op(k, grouped(text)) for k, text, *_ in cases],
        ]
    ):
        ws = apply(c, ws, "replay" + str(i), edits)
        assert ws["identities"] == pins
        assert inspect(c, workspace_id=ws["workspace_id"]) == rows
    text = printed["direct0"]
    for i, bad in enumerate(
        [
            text.replace(ids["direct"], "0" * 64),
            text.replace(ids["contract"], "e" * 64),
            text.replace('", left', '"suffix, left'),
            text.replace(", right)", ")"),
            text.replace("left, right", "left, false"),
            printed["selected0"].replace("ordering::first", "ordering::missing"),
            "{ if left < right { let inner = left; } return inner; }",
            "{ let cells=[left,right]; cells[0usize]=right;return left; }",
        ]
    ):
        assert bad != text
        err = apply(c, ws, "bad" + str(i), [op("direct0", bad)], succeeds=False)
        assert err["code"] in ("ValidationFailed", "InvalidArguments"), err
        assert (
            c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
        )
    k = "array00"
    same = apply(c, ws, "reuse", [op(k, "{ let bucket=[left,right];return bucket[0usize]; }")])
    candidates(same, {pins[k]: "proven"})
    assert inspect(c, workspace_id=ws["workspace_id"]) == rows
    # Renaming a parameter changes the signature. Changing its type
    # changes the semantic parameters too. Neither edit is published.
    base = printed[k]
    err = apply(
        c,
        same,
        "unbound",
        [op(k, base.replace("left", "front"), SIG.replace("left", "front"))],
        succeeds=False,
    )
    assert "unbound contract operand" in err["message"], err
    edits = [
        op(k, base.replace("right", "back"), SIG.replace("right", "back")),
        dict(op(k, base, SIG.replace("U8", "U16")), id="typed"),
    ]
    fresh = apply(c, same, "signature", edits)
    new = inspect(c, workspace_id=ws["workspace_id"])
    before = rows[pins[k]]
    renamed = new[fresh["identities"][k]]
    assert (
        renamed["bodyHash"] == before["bodyHash"]
        and renamed["functionSignatureHash"] != before["functionSignatureHash"]
    )
    assert renamed["canonicalBody"] == base.replace("right", "back")
    assert new[fresh["identities"]["typed"]]["bodyHash"] != before["bodyHash"]


def generate(server, work, alt, replacement, store, trivia, printed=None):
    with session(server, work / "author", store) as c:
        pubs, rows, pins, ids, v, cases = author(c, alt, replacement, trivia, printed)
        evidence = receipts(v, pins, ids, pubs[0]["version_hash"])
        replay(c, rows, pins, ids, cases)
        paths = [clean_git_package(work / p["package_name"], p) for p in pubs]
    other = "sqlite" if store == "file" else "file"
    with session(server, work / "fresh", other) as c:
        for pub, path in zip(pubs, paths):
            restored = c.call("import_package", dict(path=str(path)))
            assert restored["version_hash"] == pub["version_hash"] and restored["imports"] == pub["imports"]
    with session(server, work / "fresh", other) as c:
        raw = c.call("inspect_spg", dict(package_name=OWNER, mode="raw"))
        check_source_identities(raw["tables"], raw["manifest"], archived_function_rows(paths[1]))
        assert raw["tables"]["functions"] == rows
        ws = c.call("open_workspace", dict(package_name=OWNER))
        assert receipts(verify(c, ws), pins, ids, pubs[0]["version_hash"]) == evidence
        stale = c.call(
            "build_package",
            dict(
                package_name=OWNER,
                target="linux-x86_64",
                expected_imports={PROVIDER + ":native_package": "0" * 64},
            ),
            succeeds=False,
        )
        assert stale["code"] == "MissingDependency", stale
    texts = {k: rows[p]["canonicalBody"] for k, p in pins.items()}
    return dict(
        version=pubs[1]["version_hash"],
        provider=pubs[0]["version_hash"],
        texts=texts,
        semantic={k: [pin, rows[pin]["bodyHash"]] for k, pin in pins.items()},
        proof=evidence,
    )


def run(server, root):
    from concurrent.futures import ThreadPoolExecutor

    # No publication is merged with another spelling of itself.
    with ThreadPoolExecutor(4) as pool:
        jobs = [
            pool.submit(generate, server, root / label, alt, replacement, store, label == "trivia")
            for label, alt, replacement, store in [
                ("base", False, False, "file"),
                ("alpha", True, False, "sqlite"),
                ("repin", False, True, "sqlite"),
                ("trivia", False, False, "file"),
            ]
        ]
        base, alpha, repin, trivia = [j.result() for j in jobs]
    assert trivia == base
    # Forced fresh parse with no existing rows that could mask a broken print.
    assert generate(server, root / "printed", False, False, "file", False, alpha["texts"]) == alpha
    for label, other in [("base", repin), ("repin", base)]:
        with session(server, root / label / "fresh", "sqlite" if label == "base" else "file") as c:
            stale = c.call(
                "build_package",
                dict(
                    package_name=OWNER,
                    target="linux-x86_64",
                    expected_imports={PROVIDER + ":native_package": other["provider"]},
                ),
                succeeds=False,
            )
            assert stale["code"] == "MissingDependency", stale
    assert base["semantic"] == alpha["semantic"] == repin["semantic"]
    assert base["version"] == alpha["version"] == repin["version"]
    assert base["provider"] == alpha["provider"] != repin["provider"]
    assert base["texts"] == repin["texts"]
    assert base["proof"] == alpha["proof"]
    assert base["proof"]["direct"] == repin["proof"]["direct"]
    before, after = (dict(v["proof"]["contexts"]) for v in (base, repin))
    assert before.keys() == after.keys() and set(before.values()).isdisjoint(after.values())
    for key, text in base["texts"].items():
        renamed = alpha["texts"][key]
        if key.startswith(("terminal", "arms")):
            assert text == renamed
        elif key.startswith(("array", "store")):
            assert text.replace("cells", "samples") == renamed
        elif key.startswith(("capture", "shadow")):
            expected = text.replace("chosen", "original").replace("let original =", "let inside =", 2)
            expected = expected.replace("let inside =", "let original =", 1).replace(
                "return original", "return inside", 1
            )
            assert expected == renamed, (expected, renamed)
        else:
            assert text.replace("chosen", "original") == renamed
    return dict(
        version=base["version"],
        semantic=base["semantic"],
        texts=[digest(v["texts"]) for v in (base, alpha)],
        providers=[
            dict(version=v["provider"], query=v["proof"]["query"], contexts=digest(v["proof"]["contexts"]))
            for v in (base, repin)
        ],
    )


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        ledger = run(Path(sys.argv[1]).resolve(), Path(tmp))
        expected = Path(__file__).with_name("fixtures") / "canonical_identity_pairs.json"
        assert ledger == json.loads(expected.read_bytes()), ledger
        print("5 independent publications, 28 canonical bodies, two provider selections", digest(ledger))
