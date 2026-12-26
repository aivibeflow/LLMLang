"""Current-edition guarded scalar and fixed-array choices and exact replay."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_mutable_scalars_e2e import BYTE, rule
from unified_scalar_predicates_e2e import PLAIN, counterexample
from unified_size_spelling_e2e import apply, digest, function, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

PACKAGE = "choices"
CASES = {
    "guarded": ("""{
        let selected = if value == 0u8 { 9u8 } else { COPY };
        return selected;
    }""", "(value == 0 and result == 9) or (value != 0 and result == value)",
        "if value == 0 { 9 } else { value }"),
    "scoped": ("""{
        return if value == 0u8 {
            let fallback = 17u8;
            fallback
        } else if value == 1u8 {
            let first = 23u8;
            first
        } else {
            let saved = COPY;
            saved
        };
    }""", "(value == 0 and result == 17) or (value == 1 and result == 23) or (value > 1 and result == value)",
        "match value { 0 => 17, 1 => 23, n => n }"),
    "divide": ("""{
        let selected = if value == 0u8 { 0u8 } else { value / value };
        return selected;
    }""", "(value == 0 and result == 0) or (value != 0 and result == 1)", "u8::from(value != 0)"),
    "nested": ("""{
        let mut selected = if value == 0u8 { 5u8 } else if value == 1u8 { 6u8 } else { 7u8 };
        selected += 1;
        return selected;
    }""", "(value == 0 and result == 6) or (value == 1 and result == 7) or (value > 1 and result == 8)",
        "6 + value.min(2)"),
    "snapshot": ("""{
        let mut cells = if value == 0u8 { [9u8, 8u8] } else { [COPY, 7u8] };
        let saved = [cells[1usize], cells[0usize]];
        cells[0usize] = 12u8;
        return saved[1usize];
    }""", "(value == 0 and result == 9) or (value != 0 and result == value)",
        "if value == 0 { 9 } else { value }"),
    "pick": ("""{
        let mut cells = [value, 8u8];
        let slot = if value == 0u8 { 0usize } else { 1usize };
        let replacement = if value == 0u8 { 7u8 } else { 6u8 };
        cells[slot] = replacement;
        return cells[slot];
    }""", "(value == 0 and result == 7) or (value != 0 and result == 6)", "6 + u8::from(value == 0)"),
    "argument": ("""{
        let selected = ARG;
        return selected;
    }""", "(value == 0 and result == 1) or (value != 0 and result == value)", "value.max(1)"),
    "fresh": ("""{
        let mut result_byte = 0u8;
        for number in [1u8, 2u8] {
            let digit = if number == 1u8 { 5u8 } else { 6u8 };
            result_byte += digit;
        }
        return result_byte;
    }""", "result == 11", "11"),
    "inside": ("""{
        let bytes = [value, 7u8];
        let selected = bytes[if value == 0u8 { 1usize } else { 0usize }];
        return selected;
    }""", "(value == 0 and result == 7) or (value != 0 and result == value)",
        "if value == 0 { 7 } else { value }"),
    "compose": ("""{
        let flags = [if value == 1u8 { true } else { false }, false];
        let cells = if flags[0usize] { [3u8; 2] } else if value == 0u8 { [4u8; 2] } else { [5u8; 2] };
        return cells[1usize];
    }""", "(value == 0 and result == 4) or (value == 1 and result == 3) or (value > 1 and result == 5)",
        "[4,3,5][value.min(2) as usize]"),
}


def author(client):
    ws = apply(client, create(client, PACKAGE), "leaf", [
        rule("positive", "result == value", "value > 0"),
        {**function("copy", BYTE, "{ return value; }"), "provided_contract": local("positive")},
    ])
    ids = ws["identities"]
    call = f'call("{ids["copy"]}", "{ids["positive"]}", value)'
    for key, (text, claim, _) in CASES.items():
        argument = call.replace(", value)", ", if value == 0u8 { 1u8 } else { value })")
        ops = public_function(PACKAGE, key, BYTE, text.replace("COPY", call).replace("ARG", argument))
        ops[0]["provided_contract"] = ops[1]["public_contract"] = local(key + "_rule")
        ws = apply(client, ws, key, [rule(key + "_rule", claim), *ops])
        ids.update(ws["identities"])
        print("staged", key, flush=True)
    assert verify(client, ws)["report"]["report"]["status"] == "VERIFIED"
    pub = publish(client, ws)
    raw = client.call("inspect_spg", dict(package_name=PACKAGE, mode="raw", include_record_graph=True))
    t = raw["tables"]
    rows = t["functions"]
    for pin, row in rows.items():
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert pin == digest("llmlang-implementation/v2", dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"], provided_contract_hash=row["providedContractHash"]))
    caller = ids["guarded"]
    assert "let selected" in rows[caller]["canonicalBody"]
    scoped = rows[ids["scoped"]]["canonicalBody"]
    for name in ("fallback", "first", "saved"):
        assert f"let {name} =" in scoped and f"return {name};" in scoped
    for caller in (ids["guarded"], ids["snapshot"], ids["argument"], ids["scoped"]):
        edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
                 if e["source"]["table"] == "functions" and e["source"]["key"] == caller}
        assert ("Callee", ids["copy"]) in edges and ("RequiredContract", ids["positive"]) in edges
        claim, = [o for o in t["verification_obligations"].values() if o["kind"] == "call_compatibility" and o["callerImplHash"] == caller]
        assert (claim["callerImplHash"], claim["calleeImplHash"], claim["callerRequiredContractHash"]) == (
            caller, ids["copy"], ids["positive"])
        assert any(run["status"] == "VERIFIED" and run["obligationHash"] == claim["obligationHash"]
                   for run in t["verification_runs"].values())
    ws = client.call("open_workspace", {"package_name": PACKAGE})
    for key in CASES:
        pin = ids[key]
        edit = {**function(key, BYTE, rows[pin]["canonicalBody"]), "provided_contract": ids[key + "_rule"]}
        ws = apply(client, ws, "canonical_" + key, [edit])
        assert ws["identities"][key] == pin
    for name, src in {
        "async_choice": "let selected = if value == 0u8 { 0u8 } else { value };",
        "immutable": "let a = if true { [value] } else { [1u8] }; a[0usize] = 3u8;",
        "alias": "let a = if true { [value] } else { [1u8] }; let mut b = a;",
        "length": "let a = if true { [value] } else { [1u8, 2u8] };",
        "mixed": "let a = if true { [value] } else { [1u16] };",
        "scalar": "let a = if true { value } else { 1u16 };",
        "condition": "let a = if value { 0u8 } else { 1u8 };",
        "missing": "let a = if true { value };",
        "stale": "let a = if true { value } else { " + call.replace(ids["copy"], "f" * 64) + " };",
        "contract": "let a = if true { value } else { " + call.replace(ids["positive"], "e" * 64) + " };",
        "store": "let mut a = [value]; a[0usize] = if true { value } else { 1u8 };",
        "shortcut": "let a = false && (if value == 0u8 { true } else { false });",
        "order": "let a = [1u8 / value, if value == 0u8 { 1u8 / value } else { 2u8 }];",
    }.items():
        text = "{ " + src + " return value; }"
        signature = "async " + BYTE if name == "async_choice" else BYTE
        edit = {**function(name, signature, text), "provided_contract": ids["guarded_rule"]}
        err = apply(client, ws, name, [edit], succeeds=False)
        assert err["code"] in ("InvalidArguments", "ValidationFailed")
        assert client.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    original_scoped = CASES["scoped"][0].replace("COPY", call)
    grouped = original_scoped.replace("return if", "return ((if").replace("};", "}));")
    edit = {**function("grouped", BYTE, grouped), "provided_contract": ids["scoped_rule"]}
    ws = apply(client, ws, "grouped_scoped", [edit])
    assert ws["identities"]["grouped"] == ids["scoped"]
    for name, source in {
        "sibling": original_scoped.replace("let saved = " + call, "let saved = fallback"),
        "tail_type": original_scoped.replace("23u8", "23u16"),
        "no_value": original_scoped.replace("first\n", "first;\n"),
        "bad_pin": original_scoped.replace(ids["copy"], "f" * 64),
        "bad_rule": original_scoped.replace(ids["positive"], "e" * 64),
    }.items():
        edit = {**function(name, BYTE, source), "provided_contract": ids["scoped_rule"]}
        err = apply(client, ws, name, [edit], succeeds=False)
        assert err["code"] in ("InvalidArguments", "ValidationFailed")
        assert client.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    renamed = original_scoped.replace("saved", "retained")
    edit = {**function("alternate", BYTE, renamed), "provided_contract": ids["scoped_rule"]}
    ws = apply(client, ws, "scoped_names", [edit])
    assert ws["identities"]["alternate"] == ids["scoped"]
    original = CASES["guarded"][0].replace("COPY", call)
    edits = [{**function(name, BYTE, src), "provided_contract": ids["guarded_rule"]}
             for name, src in [("reordered", original.replace("==", "!=")),
                               ("renamed", original.replace("selected", "term"))]]
    changed = apply(client, ws, "mutations", edits)["identities"]
    assert changed["renamed"] == ids["guarded"] != changed["reordered"]
    return pub, rows



def failures(client):
    for name, source, error in [
        ("eager", "{ let a = if value == 0u8 { [1u8 / value] } else { [3u8] }; return a[0usize]; }", "DivisionByZero"),
        ("maximum", "{ let a = if value == 255u8 { value + 1u8 } else { 3u8 }; return a; }", "ArithmeticOverflow"),
        ("lost", "{ let a = if value == 0u8 { 1u8 } else { 3u8 }; return a; }", None),
    ]:
        ws = apply(client, create(client, name), "bad", [
            rule("plain", "result == 3"), *public_function(name, "test", BYTE, source)])
        witness = counterexample(client, ws, "body-postcondition")
        assert witness["observed_outcome"] == {"value": None if error else 1, "error": error}
    text = "{ let bytes = [1u8, 2u8]; let n = if value == 1u8 { 2usize } else { 0usize }; return bytes[n]; }"
    ws = apply(client, create(client, "past"), "bad", [PLAIN, *public_function("past", "test", BYTE, text)])
    witness = counterexample(client, ws, "array-bounds")
    assert (witness["index"], witness["length"]) == (2, 2)


    ws = apply(client, create(client, "badcall"), "leaf", [
        PLAIN, rule("positive", "result == value", "value > 0"),
        {**function("copy", BYTE, "{ return value; }"), "provided_contract": local("positive")},
    ])
    ids = ws["identities"]
    call = f'call("{ids["copy"]}", "{ids["positive"]}", value)'
    source = CASES["guarded"][0].replace("COPY", call).replace("==", "!=")
    ops = public_function("badcall", "test", BYTE, source)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ws = apply(client, ws, "late", ops)
    witness = counterexample(client, ws, "callee-precondition")
    assert witness["arguments"] == witness["invalid_call"]["arguments"] == {"value": 0}


def exercise(binary, root):
    pubs = {}
    for store in ("file", "sqlite"):
        with session(binary, root / ("author-" + store), store) as client:
            pub, rows = author(client)
            failures(client)
            pubs[store] = (pub["version_hash"], rows, clean_git_package(root / ("git-" + store), pub))
    assert pubs["file"][:2] == pubs["sqlite"][:2]
    for store, other in (("file", "sqlite"), ("sqlite", "file")):
        version, rows, path = pubs[other]
        with session(binary, root / store, store) as client:
            restored = client.call("import_package", dict(path=str(path)))
            assert restored["version_hash"] == version and restored["verification_status"] == "unchecked"
        with session(binary, root / store, store) as client:
            raw = client.call("inspect_spg", dict(package_name=PACKAGE, mode="raw"))
            assert raw["tables"]["functions"] == rows
            ws = client.call("open_workspace", dict(package_name=PACKAGE))
            assert verify(client, ws)["report"]["report"]["status"] == "VERIFIED"
            for level in (0, 3):
                built = client.call("build_package", dict(package_name=PACKAGE, target="linux-x86_64",
                                                           optimize=bool(level)))
                checks = []
                for key, (_, _, expected) in CASES.items():
                    fn = built["exports"][PACKAGE + "." + key]
                    checks.append(f"assert_eq!(llmlang_native::{fn}(value).unwrap(), {expected});")
                run_native_witness(root, built, level, PACKAGE,
                                   "fn main(){for value in 0..=255u8 {" + "".join(checks) + "}}")
            print(store, version, "restored, verified, executed O0 and O3", flush=True)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(), Path(tmp))
