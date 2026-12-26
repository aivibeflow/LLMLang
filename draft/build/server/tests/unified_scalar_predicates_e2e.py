"""Replay actual stdlib Boolean syntax and short-circuit checks through HTTP MCP."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, local, scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, binding, body, digest, function, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_digit_e2e import HISTORICAL_IMPL, PLAIN, slot, INTERFACE, public_interface
from unified_stdlib_vector_e2e import run_native_witness

PACKAGE = "stdlib"
SIG = "(value: U8) -> Bool"


def stock():
    root = DRAFT / "packages" / PACKAGE
    rows = json.loads((root / "functions.json").read_bytes())
    leaf, = [row for row in rows if row["implHash"] == HISTORICAL_IMPL]
    signatures = json.loads((root / "function_signatures.json").read_bytes())
    signature, = [r for r in signatures if r["functionSignatureHash"] == leaf["functionSignatureHash"]]
    assert signature["functionSignatureContent"] == SIG
    assert leaf["canonicalBody"] == "{ value >= 48u8 && value <= 57u8 }"
    return leaf


def predicate(ty="u8", op="logical_and", swap=False):
    def compare(operator, value):
        return {"kind": "compare", "operator": operator, "left": binding(0),
                "right": {"kind": "integer", "ty": ty, "value": str(value)}}
    a, b = compare("greater_or_equal", 48), compare("less_or_equal", 57)
    return body([ty], "bool", {"kind": op, "left": b if swap else a, "right": a if swap else b})


def inspect(client):
    return client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]


def author(client):
    leaf = stock()
    source = leaf["canonicalBody"]
    ws = create(client, PACKAGE)
    ops = [PLAIN, {"op": "put_contract", "id": "nonzero",
                  "rules": [{"kind": "ensures", "predicate": "result == (value != 0)"}]}, {"op": "put_contract", "id": "range_rule",
                  "rules": [{"kind": "ensures", "predicate": "result == (value >= 48 and value <= 57)"}]}]
    cases = {
        "is_ascii_digit": source,
        "proved": source,
        "swapped": "{ value <= 57u8 && value >= 48u8 }",
        "either": source.replace("&&", "||"),
        "wide": source.replace("u8", "u16"),
        "local_test": "{ let byte = value; !(byte < 48u8 || byte > 57u8) }",
        "guarded": "{ value != 0u8 && 255u8 / value >= 1u8 }",
        "zero": "{ value == 0u8 || 255u8 / value >= 1u8 }",
        "nested": "{ (value == 0u8 || value == 1u8) && !(value == 1u8) }",
        "chain": "{ value != 0u8 && value < 58u8 && 255u8 / value >= 1u8 }",
    }
    for key, src in cases.items():
        signature = SIG.replace("U8", "U16") if key == "wide" else SIG
        changes = public_function(PACKAGE, key, signature, src)
        if key in ("proved", "guarded"):
            rule = "range_rule" if key == "proved" else "nonzero"
            changes[0]["provided_contract"] = changes[1]["public_contract"] = local(rule)
        ops.extend(changes)
    ws = apply(client, ws, "predicates", ops)
    pins = ws["identities"]
    assert pins["plain"] == leaf["providedContractHash"]
    plain, digit = pins["plain"], pins["is_ascii_digit"]
    call = f'call("{digit}", "{plain}", value)'
    for key, bad in [
        ("numeric", "{ value && true }"), ("not_integer", "{ !value }"),
        ("wrong_type", "{ true && value == 0u16 }"), ("bitwise", "{ true & false }"),
        ("value_position", "{ let test = value > 0u8 && value < 4u8; return test; }"),
        ("invalid_result", "{ value == 0u8 || 255u8 / value }"),
        ("stale", "{ false && " + call.replace(digit, HISTORICAL_IMPL) + " }"),
        ("missing", "{ true || call(value) }"),
    ]:
        failure = apply(client, ws, key, [{**function(key, SIG, bad), "provided_contract": plain}], succeeds=False)
        assert failure["code"] in ("ValidationFailed", "InvalidArguments"), failure
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    changes = public_function(PACKAGE, "called", SIG, "{ value != 0u8 && " + call + " }")
    changes[0]["provided_contract"] = changes[1]["public_contract"] = plain
    ws = apply(client, ws, "call", changes)
    pins.update(ws["identities"])
    ws = apply(client, ws, "trivia", [
        {**function("alias", SIG, "{ return ((value >= 48u8) && // upper\n(value <= 57u8)); }"),
         "provided_contract": plain},
        {**function("renamed", SIG, cases["local_test"].replace("byte", "item")), "provided_contract": plain},
    ])
    assert ws["identities"]["alias"] == digit and ws["identities"]["renamed"] == pins["local_test"]
    report = verify(client, ws)
    assert report["report"]["report"]["status"] == "VERIFIED", report["report"]["report"]["status"]
    published = publish(client, ws)
    tables = inspect(client)
    rows = tables["functions"]
    assert len(rows) == len(cases) + 1
    for key, row in rows.items():
        assert row["canonicalTextVersion"] == 1
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert row["implHash"] == key == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"],
        })
    for key, ast in [("is_ascii_digit", predicate()), ("proved", predicate()),
                     ("swapped", predicate(swap=True)), ("either", predicate(op="logical_or")),
                     ("wide", predicate("u16"))]:
        assert rows[pins[key]]["semanticBody"] == ast, rows[pins[key]]
    comparison = DRAFT / "build/server/tests/fixtures/package_equivalence_snapshot.json"
    projected, = [r for r in json.loads(comparison.read_bytes())["rows"] if r["impl_hash"] == HISTORICAL_IMPL]
    assert projected["body_hash"] == rows[digit]["bodyHash"] and digit != HISTORICAL_IMPL
    assert rows[digit]["canonicalBody"] == "{ return ((value >= 48u8) && (value <= 57u8)); }"
    assert "let byte =" in rows[pins["local_test"]]["canonicalBody"]
    assert len({rows[pins[k]]["bodyHash"] for k in ("is_ascii_digit", "swapped", "either", "wide")}) == 4
    assert pins["proved"] != digit and rows[pins["proved"]]["bodyHash"] == rows[digit]["bodyHash"]
    reference, = rows[pins["called"]]["scalarReferences"]
    assert reference["reference"] == {"impl_hash": digit, "required_contract_hash": plain}
    print("digit", digit, rows[digit]["bodyHash"], published["version_hash"])
    return published, tables, pins


def native(work, built, level):
    checks = []
    for key, expected in {
        "is_ascii_digit": "digit", "proved": "digit", "swapped": "digit", "either": "true",
        "wide": "digit", "local_test": "digit", "called": "digit", "guarded": "value != 0",
        "zero": "true", "nested": "value == 0", "chain": "value > 0 && value < 58",
    }.items():
        symbol = built["exports"][PACKAGE + "." + key]
        arg = "u16::from(value)" if key == "wide" else "value"
        checks.append(f"assert_eq!(llmlang_native::{symbol}({arg}).unwrap(), {expected});")
    run_native_witness(work, built, level, "logical", """
fn main() {
    for value in 0..=255u8 {
        let digit = value.is_ascii_digit();
""" + "\n".join(checks) + "\n}}\n")


def caller(client, provider, pins):
    ws = apply(client, create(client, "consumer"), "pin", [
        PLAIN, slot(provider["version_hash"]), public_interface("required", INTERFACE, SIG),
    ])
    changes = public_function("consumer", "check", SIG, "{ value != 0u8 && stdlib::is_ascii_digit(value) }")
    changes[0]["provided_contract"] = changes[1]["public_contract"] = pins["plain"]
    ws = apply(client, ws, "package-call", changes)
    verify(client, ws)
    pub = publish(client, ws)
    row = client.call("inspect_spg", {"package_name": "consumer", "mode": "raw"})["tables"]["functions"][ws["identities"]["check"]]
    ref, = row["scalarReferences"]
    assert ref["reference"]["required_interface_hash"] == pins["is_ascii_digit_api"]
    assert ref["reference"]["required_contract_hash"] == pins["plain"]
    assert ref["reference"]["qualified_interface"] == INTERFACE
    return pub


def wrong_proof(client):
    ws = create(client, "wrong")
    changes = public_function("wrong", "test", SIG, "{ value >= 48u8 || value <= 57u8 }")
    ws = apply(client, ws, "false-proof", [
        {"op": "put_contract", "id": "plain", "rules": [
            {"kind": "ensures", "predicate": "result == (value >= 48 and value <= 57)"}]},
        *changes,
    ])
    failure = client.call("commit_workspace", scope(ws), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    # Same division and guard as the accepted predicate, in the opposite
    # order. The unguarded zero denominator must prevent publication.
    changes = public_function("unguarded", "test", SIG, "{ 255u8 / value >= 1u8 && value != 0u8 }")
    ws = apply(client, create(client, "unguarded"), "wrong-order", [
        {"op": "put_contract", "id": "plain", "rules": [
            {"kind": "ensures", "predicate": "result == (value != 0)"}]},
        *changes,
    ])
    failure = client.call("commit_workspace", scope(ws), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    assert not any(p["name"] in ("wrong", "unguarded") for p in client.call("inspect_spg", {})["packages"])


def exercise(binary, root):
    with session(binary, root / "author") as client:
        publication, tables, pins = author(client)
        wrong_proof(client)
        consumer = caller(client, publication, pins)
        path = clean_git_package(root / "provider", publication)
        dependent = clean_git_package(root / "dependent", consumer)
    for store in ("file", "sqlite"):
        state = root / store
        with session(binary, state, store) as client:
            restored = client.call("import_package", {"path": str(path)})
            assert restored["version_hash"] == publication["version_hash"]
            assert restored["verification_status"] == "unchecked"
            imported = client.call("import_package", {"path": str(dependent)})
            assert imported["imports"] == consumer["imports"]
        with session(binary, state, store) as client:
            assert inspect(client) == tables
            ws = client.call("open_workspace", {"package_name": PACKAGE})
            verify(client, ws)
            request = {"package_name": "consumer", "target": "linux-x86_64"}
            stale = client.call("build_package", {**request, "expected_imports": {}}, succeeds=False)
            assert stale["code"] == "MissingDependency", stale
            for level in (0, 3):
                built = client.call("build_package", {"package_name": PACKAGE,
                                    "target": "linux-x86_64", "optimize": bool(level)})
                native(root, built, level)
                linked = client.call("build_package", {**request, "optimize": bool(level)})
                symbol = linked["exports"]["consumer.check"]
                run_native_witness(root, linked, level, "caller", f"""
fn main() {{
    for value in 0..=255u8 {{
        assert_eq!(llmlang_native::{symbol}(value).unwrap(), value.is_ascii_digit());
    }}
}}
""")
            print(store, "restored and executed 11 predicates and a qualified caller at O0/O3")


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        exercise(Path(sys.argv[1]).resolve(), Path(root))
