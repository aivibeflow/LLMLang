"""Exact synchronous counted scalar projection through ordinary MCP."""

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

PACKAGE = "counting"
SIMPLE = """{
    let mut total = 0u8;
    let mut index = 1u8;
    while index < 4u8 { total += index; index += 1u8; }
    return total;
}"""


def author(client):
    ws = apply(client, create(client, PACKAGE), "leaf", [
        rule("positive", "result == value", "value > 0"),
        {**function("copy", BYTE, "{ return value; }"), "provided_contract": local("positive")},
    ])
    ids = ws["identities"]
    call = f'call("{ids["copy"]}", "{ids["positive"]}", index)'
    cases = {
        "sum": (SIMPLE, "result == 6"),
        "stopped": ("""{
            let mut index = 0u8;
            while index < 3u8 {
                if value == index { break; }
                index += 1u8;
            }
            return index;
        }""", "(value < 3 and result == value) or (value >= 3 and result == 3)"),
        "skip": ("""{
            let mut total = 0u8;
            let mut index = 0u8;
            while index < 3u8 {
                index += 1u8;
                if index == 2u8 { continue; }
                total += COPY;
            }
            return total;
        }""".replace("COPY", call), "result == 4"),
        "nested": ("""{
            let mut total = 0u8;
            let mut outer = 0u8;
            while outer < 2u8 {
                let mut inner = 0u8;
                while inner < 2u8 { total += 1u8; inner += 1u8; }
                outer += 1u8;
            }
            return total;
        }""", "result == 4"),
        "early": ("""{
            let mut index = 0u8;
            while index < 3u8 {
                if value == index { return value; }
                index += 1u8;
            }
            return value;
        }""", "result == value"),
    }
    for key, (source, claim) in cases.items():
        ops = public_function(PACKAGE, key, BYTE, source)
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
    caller = ids["skip"]
    assert "while" in rows[caller]["canonicalBody"] and "index" in rows[caller]["canonicalBody"]
    assert "continue" in rows[caller]["canonicalBody"] and "break" in rows[ids["stopped"]]["canonicalBody"]
    edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
             if e["source"]["table"] == "functions" and e["source"]["key"] == caller}
    assert ("Callee", ids["copy"]) in edges and ("RequiredContract", ids["positive"]) in edges
    claim, = [o for o in t["verification_obligations"].values() if o["kind"] == "call_compatibility"]
    assert (claim["callerImplHash"], claim["calleeImplHash"], claim["callerRequiredContractHash"]) == (
        caller, ids["copy"], ids["positive"])
    assert any(run["status"] == "VERIFIED" and run["obligationHash"] == claim["obligationHash"]
               for run in t["verification_runs"].values())
    ws = client.call("open_workspace", {"package_name": PACKAGE})
    for key, (text, _) in cases.items():
        pin = ids[key]
        edit = {**function(key, BYTE, rows[pin]["canonicalBody"]), "provided_contract": ids[key + "_rule"]}
        ws = apply(client, ws, "canonical_" + key, [edit])
        assert ws["identities"][key] == pin
    for key, text in {
        "unbounded": SIMPLE.replace("4u8", "value"),
        "backwards": SIMPLE.replace("index < 4u8", "4u8 < index"),
        "budget": "{ let mut i = 0u16; while i < 257u16 { i += 1u16; } return value; }",
        "progress": SIMPLE.replace("index += 1u8;", ""),
        "immutable": SIMPLE.replace("mut index", "index"),
        "write": SIMPLE.replace("total += index;", "index = 1u8;"),
        "skip_progress": SIMPLE.replace("total += index;", "if value == index { continue; }"),
        "wrong_pin": cases["skip"][0].replace(ids["copy"], "0" * 64),
        "outside": SIMPLE.replace("return total;", "break; return total;"),
    }.items():
        edit = {**function(key, BYTE, text), "provided_contract": ids["sum_rule"]}
        err = apply(client, ws, key, [edit], succeeds=False)
        assert err["code"] in ("InvalidArguments", "ValidationFailed")
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    return pub, rows


def failures(client):
    for name, body, expected in (
            ("wrong", SIMPLE.replace("4u8", "3u8"), {"value": 3, "error": None}),
            ("overflow", SIMPLE.replace("total = 0u8", "total = 251u8"), {"value": None, "error": "ArithmeticOverflow"})):
        ops = public_function(name, "test", BYTE, body)
        ws = apply(client, create(client, name), name, [rule("plain", "result == 6"), *ops])
        witness = counterexample(client, ws, "body-postcondition")
        assert witness["observed_outcome"] == expected

    ws = apply(client, create(client, "badcall"), "leaf", [
        PLAIN, rule("positive", "result == value", "value > 0"),
        {**function("copy", BYTE, "{ return value; }"), "provided_contract": local("positive")},
    ])
    ids = ws["identities"]
    call = f'call("{ids["copy"]}", "{ids["positive"]}", amount)'
    source = """{
        let mut amount = 1u8;
        let mut index = 0u8;
        while index < 3u8 {
            index += 1u8;
            if index == 3u8 { amount = value; }
            amount = COPY;
        }
        return amount;
    }""".replace("COPY", call)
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
                for key, expected in dict(sum="6", stopped="value.min(3)", skip="4", nested="4", early="value").items():
                    fn = built["exports"][PACKAGE + "." + key]
                    checks.append(f"assert_eq!(llmlang_native::{fn}(value).unwrap(), {expected});")
                run_native_witness(root, built, level, PACKAGE,
                                   "fn main(){for value in 0..=255u8 {" + "".join(checks) + "}}")
            print(store, version, "restored, verified, executed O0 and O3", flush=True)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(), Path(tmp))
