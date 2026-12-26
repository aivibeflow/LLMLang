"""Exact unsigned record choices through the ordinary named and proof paths."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_invariant_constructor import (
    ABI, TARGET, apply, create, digest, field, public_function, run_native_witness, session,
)
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_cycle_e2e import publish

PACKAGE = "pairs"
CHOICE = """{
    let source = Record_PIN { low: x, high: x };
    let copied = source;
    let selected = if copied.low == y {
        Record_PIN { high: y, low: source.high }
    } else {
        Record_PIN { low: x, high: copied.low }
    };
    return selected;
}"""
NESTED = """{
    let picked = if x < y {
        Record_PIN { low: x, high: x }
    } else if x == y {
        Record_PIN { low: y, high: x }
    } else {
        Record_PIN { low: x, high: x }
    };
    let saved = picked.high;
    return Record_PIN { low: saved, high: picked.low };
}"""
CASES = {
    "choose": CHOICE,
    "minimum": """{
        let first = Record_PIN { low: x, high: x };
        let second = Record_PIN { low: y, high: y };
        return if first.low <= second.high { first } else { second };
    }""",
    "nested": NESTED,
    "snapshot": """{
        let pair = Record_PIN { low: x, high: x };
        let copy = pair;
        let low = if x == y { y } else { copy.high };
        return Record_PIN { low: low, high: pair.low };
    }""",
    "direct": """{
        return if x == y { Record_PIN { low: y, high: x } }
            else { Record_PIN { low: x, high: x } };
    }""",
}


def layout(client, name, policy="copyable", with_type=True):
    fields = ("low", "high")
    shape = {"fields": [{"path": [k], "type": "U8"} for k in fields]}
    ops = [
        {"op": "put_state_contract", "id": "state", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": shape}]},
         "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                    "predicate": {"op": "binary", "operator": "eq",
                                  "left": field("low"), "right": field("high")}}]},
        {"op": "put_structure", "id": "pair", "name": f"{name}.Pair", "parents": [],
         "fields": [{"name": k, "type": "U8"} for k in fields],
         "copy_policy": policy, "contract_hash": local("state")},
        {"op": "put_contract", "id": "invariant_only", "rules": []},
        {"op": "put_contract", "id": "plain", "rules": [
            {"kind": "ensures", "predicate": "record_result(low = x, high = x)"}]},
        {"op": "put_structure_layout", "id": "layout", "structure": local("pair"),
         "target_abi_profile": ABI, "fields": []},
        {"op": "put_structure_type", "id": "type", "layout": local("layout")},
    ]
    return apply(client, create(client, name), "layout", ops if with_type else ops[:-2])


def ops(ids, package, key, text):
    pin = ids["pair"]
    sig = f'(x: U8, y: U8) -> {{"struct_impl_hash":"{pin}"}}'
    items = public_function(package, key, sig, text.replace("PIN", pin))
    items[0]["provided_contract"] = items[1]["public_contract"] = ids["invariant_only" if key == "minimum" else "plain"]
    for i in (0, 2):
        items[i].update(TARGET)
    return items


def verify(client, ws, ids):
    result = client.call("verify_workspace", scope(ws))
    assert result["report"]["ok"], result
    report = result["report"]["report"]
    state = report["state_construction_checks"]
    post = report["record_result_checks"]
    assert len(state) == len(CASES) and len(post) == 2 * (len(CASES) - 1)
    assert all(r["status"] == "VERIFIED" for r in state + post)
    assert all((r["layout_hash"], r["type_hash"], r["contract_hash"]) ==
               (ids["layout"], ids["type"], ids["state"]) for r in state)


def author(client):
    ws = layout(client, PACKAGE)
    ids = ws["identities"].copy()
    for key, source in CASES.items():
        ws = apply(client, ws, key, ops(ids, PACKAGE, key, source))
        ids.update(ws["identities"])
        print("staged", key, flush=True)
    verify(client, ws, ids)
    pub = publish(client, ws)
    raw = client.call("inspect_spg", dict(package_name=PACKAGE, mode="raw", include_record_graph=True))
    rows = raw["tables"]["functions"]
    ws = client.call("open_workspace", dict(package_name=PACKAGE))
    for key in CASES:
        pin = ids[key]
        row = rows[pin]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        provided = ids["invariant_only" if key == "minimum" else "plain"]
        assert pin == digest("llmlang-implementation/v2", dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"], provided_contract_hash=provided, **TARGET))
        assert row["semanticBody"]["body"]["result"] == "Record_" + ids["type"]
        edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
                 if e["source"]["key"] == pin}
        assert edges == {("Signature", row["functionSignatureHash"]), ("ProvidedContract", provided),
                         ("StructureType", ids["type"])}
        ws = apply(client, ws, "again_" + key, ops(ids, PACKAGE, key, row["canonicalBody"])[:1])
        assert ws["identities"][key] == pin
    assert "let selected" in rows[ids["choose"]]["canonicalBody"]
    for key, text in {
        "missing": CHOICE.replace(", low: source.high", ""),
        "wrong_layout": CASES["direct"].replace("low:", "wrong:"),
        "wrong_width": CASES["direct"].replace("high: x", "high: 0u16"),
        "unknown": CHOICE.replace("source.high", "source.other"),
        "width": CHOICE.replace("source.high", "1u16"),
        "duplicate": CHOICE.replace("low: source.high", "high: source.high"),
        "invalid": CHOICE.replace("PIN", "a" * 64, 1),
        "mutable": CHOICE.replace("let source", "let mut source"),
        "statement": CHOICE.replace("== y {", "== y { let z = x;"),
        "borrow": CHOICE.replace("= source;", "= &source;"),
        "over": CHOICE.replace("source.high", "256u8"),
    }.items():
        apply(client, ws, key, ops(ids, PACKAGE, key, text)[:1], succeeds=False)
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    wrong_target = ops(ids, PACKAGE, "wrong_target", CHOICE)[0]
    wrong_target.update(arch="aarch64", os="macos")
    failure = apply(client, ws, "target", [wrong_target], succeeds=False)
    assert "Linux x86-64 scope" in failure["message"]
    for key, source, same in [("rename", CHOICE.replace("copied", "snapshot"), True),
                              ("guard", CHOICE.replace("==", "!="), False)]:
        ws = apply(client, ws, key, ops(ids, PACKAGE, key, source)[:1])
        assert (ws["identities"][key] == ids["choose"]) == same
    return pub, rows, ids


def negatives(client):
    for name, text, failed in [
        ("dead", CHOICE.replace("let copied", "let ignored = Record_PIN { low: x, high: y }; let copied"),
         "state_construction_checks"),
        ("badbranch", CHOICE.replace("==", "!="), "both"),
        ("badpost", CHOICE.replace("low: x, high: copied.low", "low: y, high: y"), "record_result_checks"),
    ]:
        base = layout(client, name)
        ws = apply(client, base, "case", ops(base["identities"], name, "make", text))
        outcome = client.call("verify_workspace", scope(ws))
        assert not outcome["report"]["ok"], outcome
        for section in ("state_construction_checks", "record_result_checks"):
            rows = outcome["report"]["report"][section]
            status = "REJECTED" if failed in (section, "both") else "VERIFIED"
            assert rows and all(r["status"] == status for r in rows), rows
            if status == "REJECTED":
                if section == "state_construction_checks":
                    assert all(r["state"]["low"] != r["state"]["high"] for r in rows), rows
                assert all(r["arguments"]["x"] != r["arguments"]["y"] for r in rows), rows
        client.call("commit_workspace", scope(ws), succeeds=False)
    for name, policy, exact in [("noncopy", "forbidden", True), ("absent", "copyable", False)]:
        base = layout(client, name, policy, exact)
        error = apply(client, base, "case", ops(base["identities"], name, "make", CHOICE), succeeds=False)
        reason = "copyable layout" if exact else "missing exact record constructor layout"
        assert reason in error["message"], error


def exercise(binary, root):
    pubs = {}
    for store in ("file", "sqlite"):
        with session(binary, root / ("author-" + store), store) as client:
            pub, rows, ids = author(client)
            negatives(client)
            pubs[store] = (pub["version_hash"], rows, ids, clean_git_package(root / ("git-" + store), pub))
    assert pubs["file"][:3] == pubs["sqlite"][:3]
    for store, other in (("file", "sqlite"), ("sqlite", "file")):
        version, rows, ids, path = pubs[other]
        with session(binary, root / store, store) as client:
            restored = client.call("import_package", dict(path=str(path)))
            assert restored["version_hash"] == version and restored["verification_status"] == "unchecked"
        with session(binary, root / store, store) as client:
            raw = client.call("inspect_spg", dict(package_name=PACKAGE, mode="raw"))
            assert raw["tables"]["functions"] == rows
            ws = client.call("open_workspace", dict(package_name=PACKAGE))
            verify(client, ws, ids)
            for level in (0, 3):
                built = client.call("build_package", dict(package_name=PACKAGE, target="linux-x86_64",
                                                           optimize=bool(level)))
                checks = []
                for key in CASES:
                    fn = built["exports"][PACKAGE + "." + key]
                    want = "x.min(y)" if key == "minimum" else "x"
                    checks.append(f"let p = llmlang_native::{fn}(x,y); assert_eq!((p.low,p.high),({want},{want}));")
                run_native_witness(root, built, level, PACKAGE,
                    "fn main(){for x in 0..=255u8 {for y in 0..=255u8 {" + "".join(checks) + "}}}")
            print(store, version, "restored, verified, executed O0 and O3", flush=True)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(), Path(tmp))
