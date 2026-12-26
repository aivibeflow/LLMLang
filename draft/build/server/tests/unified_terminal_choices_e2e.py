"""Check terminal scalar branch projection through ordinary unified MCP."""

from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from mcp_e2e import local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_mutable_scalars_e2e import BYTE, rule
from unified_scalar_predicates_e2e import counterexample
from unified_size_spelling_e2e import apply, function, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

OWNER = "branches"
PROVIDER = "positive"
CHOICE = """{
    let saved = value;
    return if saved == 0u8 { 7u8 }
    else if saved == 1u8 { COPY }
    else if saved == 2u8 { 4u8 }
    else { positive::pass(saved) };
}"""
CASES = {
    "select_byte": (
        CHOICE,
        "(value == 0 and result == 7) or (value == 2 and result == 4) or (value != 0 and value != 2 and result == value)",
        "match value { 0=>7,2=>4,_=>value }",
    ),
    "shadow": (
        """{
    let saved = value;
    if saved == 0u8 {
        let saved = 5u8;
        return COPY;
    } else if saved < 8u8 {
        let before = saved;
        let saved = if before == 1u8 { 3u8 } else { before };
        return positive::pass(saved);
    }
    return COPY;
 }""",
        "(value == 0 and result == 5) or (value == 1 and result == 3) or (value > 1 and result == value)",
        "match value {0=>5,1=>3,_=>value}",
    ),
    "precedence": (
        """{
    let saved = value;
    return if !(saved > 0u8) { 9u8 } else if saved == 1u8 || saved == 2u8 && saved > 2u8 { 8u8 }
    else { COPY - (saved - 1u8) };
 }""",
        "(value == 0 and result == 9) or (value == 1 and result == 8) or (value > 1 and result == 1)",
        "match value {0=>9,1=>8,_=>1}",
    ),
}


def positive():
    return rule("required", "result == value", "value > 0")


def public(package, key, body, contract):
    ops = public_function(package, key, BYTE, body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = contract
    return ops


def author(c):
    leaf = apply(
        c,
        create(c, PROVIDER),
        "export",
        [positive(), *public(PROVIDER, "pass", "{ let output = value; return output; }", local("required"))],
    )
    assert verify(c, leaf)["report"]["report"]["status"] == "VERIFIED"
    provider = publish(c, leaf)
    ws = apply(
        c,
        create(c, OWNER),
        "retain",
        [
            positive(),
            dict(op="put_import", type="native_package", library=PROVIDER, version=provider["version_hash"]),
            dict(
                op="put_interface",
                id="retained",
                name="positive.pass",
                signature=BYTE,
                public_contract=local("required"),
            ),
            dict(function("copy", BYTE, "{ return value; }"), provided_contract=local("required")),
        ],
    )
    ids = ws["identities"]
    assert ids["retained"] == leaf["identities"]["pass_api"]
    call = f'call("{ids["copy"]}", "{ids["required"]}", saved)'
    for key, (source, claim, _) in CASES.items():
        ws = apply(
            c,
            ws,
            key,
            [
                rule(key + "_contract", claim),
                *public(OWNER, key, source.replace("COPY", call), local(key + "_contract")),
            ],
        )
        ids.update(ws["identities"])
    ids["provider"] = leaf["identities"]["pass"]
    evidence = check_proof(c, ws, ids, provider["version_hash"])
    pub = publish(c, ws)
    t = inspect(c, Path(pub["package_path"]), ids)
    controls(c, t, ids, call)
    return [provider, pub], t, ids, evidence


def check_proof(c, ws, ids, version):
    v = verify(c, ws)
    report = v["report"]["report"]
    assert report["status"] == "VERIFIED"
    assert sorted(
        (r["caller_impl_hash"], r["callee_impl_hash"], r["required_contract_hash"]) for r in report["calls"]
    ) == sorted((ids[k], ids["copy"], ids["required"]) for k in CASES)
    base = "/canonical_body/body/statements/1/else_branch/0/"
    sites = {
        ids["select_byte"]: base + "else_branch/0/else_branch/0/initializer",
        ids["shadow"]: base + "then_branch/3/value",
    }
    contexts = {}
    for check in v["dependency_upgrade"]["checks"]:
        caller = check["caller_impl_hash"]
        assert check["call_site"] == sites[caller]
        assert check["status"] == "VERIFIED" and check["assumptions"] == []
        assert check["qualified_interface"] == "positive.pass" and check["candidate_version"] == version
        assert check["required_interface_hash"] == check["candidate_interface_hash"] == ids["retained"]
        assert check["impl_hash"] == ids["provider"]
        assert check["provided_contract_hash"] == check["required_contract_hash"] == ids["required"]
        key = (caller, check["target"]["arch"], check["target"]["os"])
        assert key not in contexts
        contexts[key] = check["verification_context_hash"]
    assert len(contexts) == len(set(contexts.values())) == 28
    return report["boogie_source_sha256"], contexts


def inspect(c, path, ids):
    raw = c.call("inspect_spg", dict(package_name=OWNER, mode="raw"))
    t = raw["tables"]
    check_source_identities(t, raw["manifest"], archived_function_rows(path))
    rows = t["functions"]
    for k in CASES:
        pin = ids[k]
        row = rows[pin]
        assert row["providedContractHash"] == ids[k + "_contract"]
        assert "let saved = value;" in row["canonicalBody"]
        (ob,) = [
            o
            for o in t["verification_obligations"].values()
            if o["kind"] == "call_compatibility" and o["callerImplHash"] == pin
        ]
        assert (ob["calleeImplHash"], ob["callerRequiredContractHash"]) == (ids["copy"], ids["required"])
        assert any(
            r["status"] == "VERIFIED" and r["obligationHash"] == ob["obligationHash"]
            for r in t["verification_runs"].values()
        )
    saved, outer = rows[ids["select_byte"]]["semanticBody"]["body"]["statements"]
    assert saved["id"] == 1 and outer["then_branch"][0]["kind"] == "return"
    first, returned = outer["else_branch"]
    second, linked = first["else_branch"]
    for node, number in [(first, 0), (second, 1)]:
        assert node["condition"]["right"]["value"] == str(number + 1)
        for branch in ("then_branch", "else_branch"):
            stmt = node[branch][-1]
            assert stmt["kind"] == "temp_let" and stmt["id"] == 2**31 + number
    assert returned["value"]["id"] == 2**31 and linked["initializer"]["id"] == 2**31 + 1
    assert first["then_branch"][0]["initializer"]["reference"]["impl_hash"] == ids["copy"]
    assert second["else_branch"][0]["initializer"]["reference"]["required_interface_hash"] == ids["retained"]
    assert rows[ids["shadow"]]["canonicalBody"].count("let saved =") == 3
    text = rows[ids["precedence"]]["canonicalBody"]
    assert "((saved == 1u8) || ((saved == 2u8) && (saved > 2u8)))" in text and " - (saved - 1u8)" in text
    return t


def controls(c, t, ids, call):
    ws = c.call("open_workspace", dict(package_name=OWNER))

    def edit(label, body, key="select_byte"):
        return dict(function(label, BYTE, body), provided_contract=ids[key + "_contract"])

    printed = [edit(k, t["functions"][ids[k]]["canonicalBody"], k) for k in CASES]
    replay = apply(c, ws, "printed", printed)
    assert replay["identities"] == {k: ids[k] for k in CASES}
    body = CHOICE.replace("COPY", call)
    nested = body.replace("else if saved == 1u8", "else { if saved == 1u8").replace("};", "} };")
    duplicate = body.replace(call, call + ", " + call)
    bad = [
        body.replace(ids["copy"], "0" * 64),
        body.replace(ids["required"], "f" * 64),
        body.replace('", "', '"suffix, "'),
        body.replace('", saved)', '"suffix, saved)'),
        body.replace(call, "/* " + call + " */"),
        duplicate,
        body.replace("positive::pass", "positive::missing"),
        body.replace("else { positive::pass(saved) }", ""),
        body.replace("4u8", "positive::pass(saved, saved)"),
        body.replace("4u8", "true"),
        "{ let choice = if value == 0u8 { let inner = 1u8; inner } else { value }; return choice; }",
        "{ if value == 0u8 { let local = 1u8; return local; } else { return local; } }",
        body.replace("7u8", "let x = 7u8; x"),
        body.replace("4u8", "return 4u8;"),
        "{ if value == 0u8 { let taken = 1u8; } return taken; }",
        "{ if value == 0u8 { return 1u8; } else { return value; } return 9u8; }",
        "{ if value == 0u8 { return 1u8; let late = 3u8; } return value; }",
    ]
    for i, text in enumerate(bad):
        err = apply(c, replay, "bad" + str(i), [edit("broken", text)], succeeds=False)
        assert err["code"] in ("InvalidArguments", "ValidationFailed"), err
        assert (
            c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"]
            == replay["revision"]
        )
    same = apply(
        c,
        replay,
        "equivalent",
        [
            edit("nested", nested),
            edit("alias", body.replace("saved", "prior")),
            edit("trivia", body.replace("return", f"/* {call} */ return")),
        ],
    )
    assert set(same["identities"].values()) == {ids["select_byte"]}
    other = apply(
        c,
        same,
        "grouping",
        [
            edit(
                "grouping",
                CASES["precedence"][0]
                .replace("COPY", call)
                .replace("saved == 1u8 || saved == 2u8", "(saved == 1u8 || saved == 2u8)"),
                "precedence",
            )
        ],
    )
    assert other["identities"]["grouping"] != ids["precedence"]


def negative(c):
    ws = apply(
        c,
        create(c, "failing"),
        "helper",
        [positive(), dict(function("copy", BYTE, "{ return value; }"), provided_contract=local("required"))],
    )
    ids = ws["identities"]
    call = f'call("{ids["copy"]}", "{ids["required"]}", value)'
    text = "{ return if value > 1u8 { value } else if value == 0u8 { " + call + " } else { 1u8 }; }"
    ws = apply(
        c, ws, "guard", [rule("post", "result == value"), *public("failing", "bad", text, local("post"))]
    )
    witness = counterexample(c, ws, "callee-precondition")
    assert witness["arguments"] == witness["invalid_call"]["arguments"] == {"value": 0}
    text = "{ let saved = value; if value == 0u8 { let saved = 1u8; return saved; } return saved; }"
    ws = apply(
        c,
        create(c, "wrong_exit"),
        "exit",
        [rule("post", "result == value"), *public("wrong_exit", "bad", text, local("post"))],
    )
    witness = counterexample(c, ws, "body-postcondition")
    assert witness["arguments"] == {"value": 0} and witness["observed_outcome"] == {"value": 1, "error": None}


def exercise(server, root):
    saved = {}
    baseline = None
    for store in ("file", "sqlite"):
        with session(server, root / ("author-" + store), store) as c:
            pubs, t, ids, evidence = author(c)
            if baseline is not None:
                assert baseline == (ids, evidence)
            baseline = (ids, evidence)
            negative(c)
            saved[store] = [
                (p["version_hash"], clean_git_package(root / store / p["package_name"], p)) for p in pubs
            ]
            print(store, ids["select_byte"], saved[store][1][0], flush=True)
    for store, other in (("file", "sqlite"), ("sqlite", "file")):
        state = root / ("clean-" + store)
        with session(server, state, store) as c:
            for version, path in saved[other]:
                pub = c.call("import_package", dict(path=str(path)))
                assert pub["version_hash"] == version and pub["verification_status"] == "unchecked"
        with session(server, state, store) as c:
            again = inspect(c, path, ids)
            for key in (
                "functions",
                "contracts",
                "interfaces",
                "bindings",
                "imports",
                "verification_obligations",
            ):
                assert t[key] == again[key], key
            ws = c.call("open_workspace", dict(package_name=OWNER))
            assert check_proof(c, ws, ids, saved[other][0][0]) == evidence
            for level in (0, 3):
                built = c.call(
                    "build_package", dict(package_name=OWNER, target="linux-x86_64", optimize=bool(level))
                )
                checks = []
                for key, (_, _, expected) in CASES.items():
                    symbol = built["exports"][OWNER + "." + key]
                    checks.append(f"assert_eq!(llmlang_native::{symbol}(value).unwrap(),{expected});")
                run_native_witness(
                    root, built, level, OWNER, "fn main(){for value in 0..=255u8 {" + "".join(checks) + "}}"
                )
        print(store, "recovered and executed", flush=True)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(), Path(tmp))
