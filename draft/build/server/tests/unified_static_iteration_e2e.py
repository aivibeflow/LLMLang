"""Current-edition fixed traversal, checked control and exact replay."""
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

PACKAGE = "iteration"
CASES = {
    "ordered": ("""{
        let mut result_byte = 0u8;
        let digits = [1u8, 2u8, 3u8];
        for digit in digits { result_byte *= 4u8; result_byte += COPY; }
        return result_byte;
    }""", "result == 27", "27"),
    "branch": ("""{
        let mut total = 0u8;
        for step in [1u8, 2u8, 3u8, 4u8] {
            if step == 2u8 {
                if value == 0u8 { break; } else { continue; }
            }
            total += step;
        }
        return total;
    }""", "(value == 0 and result == 1) or (value != 0 and result == 8)", "if value == 0 { 1 } else { 8 }"),
    "nested": ("""{
        let mut acc = 0u8;
        for _ in [true; 2] {
            for number in [1u8, 2u8, 3u8] {
                if number == 2u8 { break; }
                acc += number;
            }
            if acc == 1u8 { continue; }
            acc += 4u8;
        }
        return acc;
    }""", "result == 6", "6"),
    "early": ("""{
        let digit = value;
        for digit in [3u8, 7u8] {
            if digit == value { return 42u8; }
        }
        return digit;
    }""", "((value == 3 or value == 7) and result == 42) or (value != 3 and value != 7 and result == value)",
        "if value == 3 || value == 7 { 42 } else { value }"),
    "zero": ("""{
        let mut digit = 0u8;
        let mut saved = value;
        while digit < 0u8 { saved = COPY; digit += 1u8; }
        return saved;
    }""", "result == value", "value"),
    "inclusive": ("""{
        let mut at = 1u8;
        let limit = 3u8;
        while at <= limit && value != 0u8 { at += 1u8; }
        return at;
    }""", "(value == 0 and result == 1) or (value != 0 and result == 4)", "if value == 0 { 1 } else { 4 }"),
    "extent": ("""{
        let bytes = [1u8, 2u8, 3u8];
        let mut total = 0u8;
        let mut offset = 0usize;
        while offset < slice::len(bytes) {
            total += bytes[offset];
            offset += 1usize;
        }
        return total;
    }""", "result == 6", "6"),
    "mixed": ("""{
        let mut total = 0u8;
        let mut index = 0u8;
        while index < 2u8 {
            for amount in [1u8, 2u8] { total += amount; }
            index += 1u8;
            if value == 1u8 { continue; }
            total += 1u8;
        }
        return total;
    }""", "(value == 1 and result == 6) or (value != 1 and result == 8)", "if value == 1 { 6 } else { 8 }"),
}


def author(client):
    ws = apply(client, create(client, PACKAGE), "leaf", [
        rule("positive", "result == value", "value > 0"),
        {**function("copy", BYTE, "{ return value; }"), "provided_contract": local("positive")},
    ])
    ids = ws["identities"]
    call = f'call("{ids["copy"]}", "{ids["positive"]}", digit)'
    for key, (text, claim, _) in CASES.items():
        ops = public_function(PACKAGE, key, BYTE, text.replace("COPY", call))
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
    caller = ids["ordered"]
    assert "for digit in digits" in rows[caller]["canonicalBody"]
    for caller in (ids["ordered"], ids["zero"]):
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
        "immutable": "for digit in [value] { digit = 3u8; }",
        "leak": "for digit in [value] { if digit == 0u8 { break; } } return digit;",
        "mixed_types": "for _ in [1u8, 1u16] { break; }",
        "non_array": "for _ in value { break; }",
        "range": "for _ in 0..value { break; }",
        "write": "let mut a = [1u8]; for _ in a { a[0] = 2u8; }",
        "stale": "for digit in [1u8] { let out = " + call.replace(ids["copy"], "f" * 64) + "; }",
        "counter": "let mut i = 0u8; while i < 2u8 { for _ in [1u8] { i = 0u8; } i += 1u8; }",
        "progress": "let mut i = 0u8; while i < 2u8 { if value == 0u8 { continue; } i += 1u8; }",
        "dynamic": "let mut i = 0u8; while i <= value { i += 1u8; }",
        "budget": "for _ in [true; 128] { for _ in [true; 128] { break; } }",
        "guard": "let mut i = 0u8; while i < 3u8 || value == 0u8 { i += 1u8; }",
    }.items():
        text = "{ " + src + (" }" if name == "leak" else " return value; }")
        edit = {**function(name, BYTE, text), "provided_contract": ids["ordered_rule"]}
        err = apply(client, ws, name, [edit], succeeds=False)
        assert err["code"] in ("InvalidArguments", "ValidationFailed")
        assert client.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    original = CASES["ordered"][0].replace("COPY", call)
    edits = [{**function(name, BYTE, src), "provided_contract": ids["ordered_rule"]}
             for name, src in [("reordered", original.replace("1u8, 2u8", "2u8, 1u8")),
                               ("renamed", original.replace("digit", "term"))]]
    changed = apply(client, ws, "mutations", edits)["identities"]
    assert changed["renamed"] == ids["ordered"] != changed["reordered"]
    return pub, rows



def failures(client):
    for name, source, error in [
        ("eager", "{ for _ in [value, 1u8 / 0u8] { break; } return value; }", "DivisionByZero"),
        ("maximum", "{ let mut i = 254u8; while i <= 255u8 { i += 1u8; } return value; }", "ArithmeticOverflow"),
        ("lost", "{ let mut out = 0u8; for n in [1u8, 2u8] { if n == 2u8 { break; } out += n; } return out; }", None),
    ]:
        ws = apply(client, create(client, name), "bad", [
            rule("plain", "result == 3"), *public_function(name, "test", BYTE, source)])
        witness = counterexample(client, ws, "body-postcondition")
        assert witness["observed_outcome"] == {"value": None if error else 1, "error": error}
    text = "{ let bytes = [1u8, 2u8]; for n in [0usize, 2usize] { if bytes[n] == 0u8 { break; } } return value; }"
    ws = apply(client, create(client, "past"), "bad", [PLAIN, *public_function("past", "test", BYTE, text)])
    witness = counterexample(client, ws, "array-bounds")
    assert (witness["index"], witness["length"]) == (2, 2)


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
