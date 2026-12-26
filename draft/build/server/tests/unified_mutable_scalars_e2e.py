"""Ordinary scalar writes across branch joins, proofs, named replay and native code."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_scalar_predicates_e2e import PLAIN, counterexample
from unified_size_spelling_e2e import apply, binding, body, digest, function, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

PACKAGE = "writes"
BYTE = "(value: U8) -> U8"
FLAG = "(value: U8) -> Bool"
WIDE = "(value: U16) -> U8"


def examples():
    # Extract existing scalar statements only. Neither the surrounding byte
    # loop nor the iterator or closure is part of this scalar proof.
    rows = json.loads((DRAFT / "build/server/tests/fixtures/bootstrap_spg_framing/functions.json").read_bytes())
    source, = [r["canonicalBody"] for r in rows if r["implHash"] ==
               "3c7d8a242c587b1f459453af53ba31654cf4b4e4831f6639eb3ea019d4b92f1d"]
    fragments = [s.strip() for s in source.splitlines() if s.strip() in {
        "let mut quoted = false;", "let mut token_end = false;", "quoted = !quoted;", "token_end = !quoted;"}]
    start, end, toggle, update = fragments
    quote = f"{{ {start} {end} if value == 34u8 {{ {toggle} }} {update} return token_end; }}"
    iterator = Path(__file__).with_name("owned_iterator_filter.py").read_text()
    init, step = [s.strip() for s in iterator.splitlines() if s.strip() in {
        "let mut index: U8 = 0;", "index += 1;"}]
    return quote, f"{{ {init} {step} return index; }}"


def rule(key, ensures, requires=None):
    rules = [{"kind": "ensures", "predicate": ensures}]
    if requires:
        rules.insert(0, {"kind": "requires", "predicate": requires})
    return {"op": "put_contract", "id": key, "rules": rules}


def inspect(client):
    return client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]


def author(client):
    quote, count = examples()
    ws = apply(client, create(client, PACKAGE), "helpers", [
        PLAIN, rule("positive", "result == (value > 0)", "value > 0"), rule("same", "result == flag"),
        {**function("positive_leaf", FLAG, "{ return value > 0u8; }"), "provided_contract": local("positive")},
        {**function("identity", "(flag: Bool) -> Bool", "{ return flag; }"), "provided_contract": local("same")},
    ])
    ids = ws["identities"]
    test = f'call("{ids["positive_leaf"]}", "{ids["positive"]}", current)'
    copy = f'call("{ids["identity"]}", "{ids["same"]}", valid && {test})'
    chain = """{
        let mut current: U8 = value;
        let mut valid: Bool = false;
        if current == 0u8 { current = 1u8; } else {
            if current == 255u8 { current -= 1u8; }
        }
        valid = current != 0u8 && 255u8 / current > 0u8;
        valid = COPY;
        if valid && (current < 255u8 || current + 1u8 > current) {
            current += 1u8;
        }
        return valid && current > 1u8;
    }""".replace("COPY", copy)
    cases = {
        "quote": (FLAG, quote, "result == (value != 34)"),
        "count": (BYTE, count, "result == 1"),
        "chain": (FLAG, chain, "result == (value == value)"),
        "skip": (FLAG, """{
            let mut current = value;
            if current == 7u8 { current = 0; }
            let mut valid: Bool = false;
            valid = current == 0u8 || (TEST && 255u8 / current > 0u8);
            return valid;
        }""".replace("TEST", test), "result == (value == value)"),
        "first": (BYTE, "{ let mut score = value; score = 1u8; score = 2u8; return score; }", "result == 2"),
        "last": (BYTE, "{ let mut score = value; score = 2u8; score = 1u8; return score; }", "result == 1"),
        "snapshot": (BYTE, """{
            let mut score = value;
            let before = score;
            if score < 128u8 { score *= (2); score /= 2u8; } else { score -= 1; score += 1; }
            if score != before { return 0u8; }
            return score;
        }""", "result == value"),
        "narrow": (WIDE, """{
            let mut current = value;
            if current > 255u16 { current = 0u16; }
            let mut result_byte = 0u8;
            result_byte = current as U8;
            return result_byte;
        }""", "(value > 255 and result == 0) or (value <= 255 and result == value)"),
    }
    changes = []
    for key, (signature, source, claim) in cases.items():
        operations = public_function(PACKAGE, key, signature, source)
        contract = key + "_rule"
        operations[0]["provided_contract"] = operations[1]["public_contract"] = local(contract)
        changes.extend([rule(contract, claim), *operations])
    ws = apply(client, ws, "writes", changes)
    ids.update(ws["identities"])
    for key, source in {
        "immutable": "let x = value; x = 1u8;",
        "parameter": "value = 1u8;",
        "local_scope": "if value == 0u8 { let mut x = value; } x = 1u8;",
        "wrong_width": "let mut x: U8 = value; x += 1i64;",
        "too_large": "let mut x: U8 = value; x += 256;",
        "bool_arithmetic": "let mut x = true; x += false;",
        "bad_branch": "let mut x = value; if false { x = false; }",
        "borrow": "let mut x = value; let y = &mut x; *y = 1u8;",
        "bad_place": "let mut x = value; x[0] = value;",
        "stale": 'let mut x = false; x = false && ' + test.replace(ids["positive_leaf"], "a" * 64).replace("current", "value") + ";",
    }.items():
        edit = {**function(key, BYTE, "{ " + source + " return value; }"), "provided_contract": ids["plain"]}
        failure = apply(client, ws, key, [edit], succeeds=False)
        assert failure["code"] in ("InvalidArguments", "ValidationFailed"), failure
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    equivalent = count.replace("index += 1;", "// same write\n index = (index + (1));").replace("index", "total")
    ws = apply(client, ws, "same", [{**function("expanded", BYTE, equivalent),
                                     "provided_contract": ids["count_rule"]}])
    assert ws["identities"]["expanded"] == ids["count"]
    verified = verify(client, ws)["report"]["report"]
    assert verified["status"] == "VERIFIED", verified["status"]
    pub = publish(client, ws)
    tables = inspect(client)
    rows = tables["functions"]
    for pin, row in rows.items():
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert pin == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"]})
    assert rows[ids["first"]]["bodyHash"] != rows[ids["last"]]["bodyHash"]
    expected = body(["u8"], "u8", binding(1))
    statements = expected["body"]["statements"]
    statements.insert(0, {"kind": "let", "id": 1, "ty": "u8", "initializer": binding(0)})
    for n in (1, 2):
        statements.insert(n, {"kind": "assign", "place": {"kind": "local", "id": 1},
                              "value": {"kind": "integer", "ty": "u8", "value": str(n)}})
    assert rows[ids["first"]]["semanticBody"] == expected, rows[ids["first"]]
    assert "let mut index: U8" in rows[ids["count"]]["canonicalBody"]
    assert "let mut valid: Bool" in rows[ids["chain"]]["canonicalBody"]
    assert {r["reference"]["impl_hash"] for r in rows[ids["chain"]]["scalarReferences"]} == {
        ids["positive_leaf"], ids["identity"]}
    ws = client.call("open_workspace", {"package_name": PACKAGE})
    edits = [{**function(k, sig, rows[ids[k]]["canonicalBody"]), "provided_contract": ids[k + "_rule"]}
             for k, (sig, _, _) in cases.items()]
    again = apply(client, ws, "reparse", edits)
    assert all(again["identities"][k] == ids[k] for k in cases)
    swapped = count.replace("index += 1;", "index = 1 + index;")
    edit = {**function("swapped", BYTE, swapped), "provided_contract": ids["count_rule"]}
    flipped = apply(client, again, "flipped", [edit])
    assert flipped["identities"]["swapped"] != ids["count"]
    print("verified and reauthored", pub["version_hash"], rows[ids["first"]]["bodyHash"])
    return pub, tables


def failures(client):
    # All three errors depend on the updated outer local crossing a join.
    # Replaying the branch in a discarded clone loses the counterexample.
    for key, source, error in [
        ("overflow", "number = 255u8;", "ArithmeticOverflow"),
        ("division", "number = 0u8;", "DivisionByZero"),
        ("lost", "number = 2u8;", None),
    ]:
        update = {"overflow": "number += 1u8;", "division": "number /= number;", "lost": ""}[key]
        text = ("{ let mut number = 1u8; if value == 7u8 { if number == 1u8 { " +
                source + " } } else { return 1u8; } " + update + " return number; }")
        changes = public_function(key, "test", BYTE, text)
        ws = apply(client, create(client, key), key, [rule("plain", "result == 1"), *changes])
        witness = counterexample(client, ws, "body-postcondition")
        assert witness["arguments"] == {"value": 7}
        assert witness["observed_outcome"] == {"value": None if error else 2, "error": error}

    source = """{
        let mut narrowed = 0u8;
        let mut current = 0u16;
        if value == 256u16 { current = value; }
        narrowed = current as U8;
        return narrowed;
    }"""
    ws = apply(client, create(client, "badcast"), "cast", [
        PLAIN, *public_function("badcast", "test", WIDE, source)])
    failure = counterexample(client, ws, "narrowing-range")
    assert failure["observed_value"] == failure["arguments"]["value"] == 256
    ws = apply(client, create(client, "badcall"), "helper", [
        PLAIN, rule("positive", "result == (value > 0)", "value > 0"),
        {**function("leaf", FLAG, "{ return value > 0u8; }"), "provided_contract": local("positive")},
    ])
    pins = ws["identities"]
    call = f'call("{pins["leaf"]}", "{pins["positive"]}", current)'
    source = """{
        let mut current = 1u8;
        if value == 9u8 { current = 0u8; }
        let mut valid: Bool = true;
        valid = current == 0u8 && CALL;
        return valid;
    }""".replace("CALL", call)
    changes = public_function("badcall", "test", FLAG, source)
    changes[0]["provided_contract"] = changes[1]["public_contract"] = pins["plain"]
    ws = apply(client, ws, "precondition", changes)
    witness = counterexample(client, ws, "callee-precondition")
    assert witness["arguments"] == {"value": 9} and witness["invalid_call"]["arguments"] == {"value": 0}
    assert {p["name"] for p in client.call("inspect_spg", {})["packages"]} == {PACKAGE}
    print("confirmed five source counterexamples")


def native(root, built, level):
    def call(key):
        return "llmlang_native::" + built["exports"][PACKAGE + "." + key] + "(value).unwrap()"
    checks = [f"assert_eq!({call(key)}, {result});" for key, result in {
        "quote": "value != 34", "count": "1", "chain": "true", "skip": "true",
        "first": "2", "last": "1", "snapshot": "value",
    }.items()]
    run_native_witness(root, built, level, "writes", """
fn main() {
    for value in 0..=255u8 {
""" + "\n".join(checks) + f"""
    }}
    for value in 0..=65535u16 {{
        assert_eq!({call('narrow')}, u8::try_from(value).unwrap_or(0));
    }}
}}
""")


def exercise(binary, root):
    versions = []
    for store in ("file", "sqlite"):
        with session(binary, root / ("author-" + store), store) as client:
            pub, tables = author(client)
            failures(client)
            package = clean_git_package(root / ("published-" + store), pub)
            versions.append((pub["version_hash"], tables, package))
    assert versions[0][0] == versions[1][0]
    assert versions[0][1]["functions"] == versions[1][1]["functions"]
    # Each fresh store consumes the other backend's committed package.
    for store, (version, tables, package) in zip(("sqlite", "file"), versions):
        state = root / store
        with session(binary, state, store) as client:
            restored = client.call("import_package", {"path": str(package)})
            assert restored["version_hash"] == version and restored["verification_status"] == "unchecked"
        with session(binary, state, store) as client:
            assert inspect(client) == tables
            ws = client.call("open_workspace", {"package_name": PACKAGE})
            assert verify(client, ws)["report"]["report"]["status"] == "VERIFIED"
            for level in (0, 3):
                built = client.call("build_package", {"package_name": PACKAGE,
                                    "target": "linux-x86_64", "optimize": bool(level)})
                native(root, built, level)
            print(store, "restored, verified, executed O0 and O3")


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        exercise(Path(sys.argv[1]).resolve(), Path(root))
