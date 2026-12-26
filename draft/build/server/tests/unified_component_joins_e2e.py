"""Check complete guarded component construction and exact path evidence."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_invariant_constructor import (
    TARGET, apply, create, digest, field, public_function, run_native_witness, scope, session,
)
from unified_parent_record import declaration, invariant
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_cycle_e2e import publish

PACKAGE = "joins"


def components(name, forbidden=None):
    part = declaration(name, "part", "amount")
    part[1]["fields"].append(dict(name="ready", type="Bool"))
    part[0]["state_signature"]["roles"][0]["shape"]["fields"].append(dict(path=["ready"], type="Bool"))
    part[0]["rules"].append(dict(kind="invariant", check_boundary="write", predicate=field("ready")))
    pair = declaration(name, "pair", "total", [("left", "part"), ("right", "part")])
    pair[1]["fields"].insert(0, dict(name="extra", type=dict(struct_impl_hash=local("part"))))
    pair[2]["fields"].append(dict(name="extra", options=[dict(layout_hash=local("partlayout"))]))
    pair[0] = invariant("pairrules", ["left", "amount"], "le")
    pair[0]["rules"][0]["predicate"]["right"]["value"] = 5
    if forbidden != "part":
        part[1]["copy_policy"] = "copyable"
    if forbidden is None:
        pair[1]["copy_policy"] = "copyable"
    holder = declaration(name, "holder", "stamp")
    holder[1]["fields"].insert(0, dict(name="item", type=dict(struct_impl_hash=local("pair"))))
    holder[2]["fields"].append(dict(name="item", options=[dict(layout_hash=local("pairlayout"))]))
    if forbidden is None:
        holder[1]["copy_policy"] = "copyable"
    return [dict(op="put_contract", id="plain", rules=[]), *part, *pair, *holder]


def layout(client, name, forbidden=None):
    return apply(client, create(client, name), "layout", components(name, forbidden))


def component(amount, ready="true"):
    return f"Record_PART {{ amount: {amount}, ready: {ready} }}"


def record(left, right, extra, total):
    return f"Record_PAIR {{ left: {left}, right: {right}, extra: {extra}, total: {total} }}"


LEFT = "if x < y { " + component("1i64") + " } else { " + component("5i64") + " }"
RIGHT = "if x >= 0i64 { " + component("x") + " } else { " + component("0i64") + " }"
EXTRA = "if flag { " + component("2i64", "flag") + " } else { " + component("3i64") + " }"
FIRST = record(LEFT, RIGHT, EXTRA, "x")
SECOND = record(component("0i64"), component("7i64"), component("9i64"), "y")
WHOLE = "{ return if flag { " + FIRST + " } else { " + SECOND + " }; }"
MEMBERS = "{ " + FIRST + " }"
EDGE = "{ if x == -9223372036854775808i64 { " + SECOND + " } else if x < y { " + FIRST + " } else { " + SECOND + " } }"
WRAP = "{ Record_HOLDER { item: if flag { " + FIRST + " } else { " + SECOND + " }, stamp: 0i64 } }"
CASES = dict(whole=WHOLE, members=MEMBERS, edge=EDGE, wrap=WRAP)


def ops(ids, name, key, source):
    root = "holder" if "HOLDER" in source or ids["holder"] in source else "pair"
    sig = f'(x: I64, y: I64, flag: Bool) -> {{"struct_impl_hash":"{ids[root]}"}}'
    text = source.replace("HOLDER", ids["holder"]).replace("PART", ids["part"]).replace("PAIR", ids["pair"])
    items = public_function(name, key, sig, text)
    items[0]["provided_contract"] = items[1]["public_contract"] = ids["plain"]
    items[0].update(TARGET)
    items[2].update(TARGET)
    return items


def verify(client, ws, ids):
    result = client.call("verify_workspace", scope(ws))
    assert result["report"]["ok"], result
    rows = result["report"]["report"]["state_construction_checks"]
    assert len(rows) == len(CASES)*7+1, rows
    for key in CASES:
        checks = [c for c in rows if c["implementation_hash"] == ids[key]]
        paths = [[], ["extra"], ["extra"], ["left"], ["left"], ["right"], ["right"]]
        if key == "wrap":
            paths = [[]] + [["item", *p] for p in paths]
        assert sorted(c["component_path"] for c in checks) == paths, checks
        root = "holder" if key == "wrap" else "pair"
        for c in checks:
            path = c["component_path"]
            node = "pair" if path == ["item"] else "part" if path else root
            assert c["status"] == "VERIFIED" and c["struct_impl_hash"] == ids[node]
            assert (c["contract_hash"], c["type_hash"], c["layout_hash"]) == (
                ids[node+"rules"], ids[node+"type"], ids[node+"layout"])
            assert (c["root_type_hash"], c["root_layout_hash"]) == (ids[root+"type"], ids[root+"layout"])
    return rows


def author(client):
    ws = layout(client, PACKAGE)
    ids = ws["identities"].copy()
    for key, source in CASES.items():
        ws = apply(client, ws, key, ops(ids, PACKAGE, key, source))
        ids.update(ws["identities"])
        print("staged", key, flush=True)
    assert verify(client, ws, ids) == verify(client, ws, ids)
    pub = publish(client, ws)
    raw = client.call("inspect_spg", dict(package_name=PACKAGE, mode="raw", include_record_graph=True))
    rows = raw["tables"]["functions"]
    ws = client.call("open_workspace", dict(package_name=PACKAGE))
    for key in CASES:
        pin = ids[key]
        row = rows[pin]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert pin == digest("llmlang-implementation/v2", dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"], provided_contract_hash=ids["plain"], **TARGET))
        edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
                 if e["source"]["key"] == pin}
        root = "holder" if key == "wrap" else "pair"
        expected = {("Signature", row["functionSignatureHash"]), ("ProvidedContract", ids["plain"]),
                         ("StructureType", ids[root+"type"]), ("Structure", ids["part"]),
                         ("Structure", ids["pair"])}
        if key == "wrap":
            expected.add(("Structure", ids["holder"]))
        assert edges == expected, edges
        ws = apply(client, ws, "again_" + key, ops(ids, PACKAGE, key, row["canonicalBody"])[:1])
        assert ws["identities"][key] == pin
    assert "if flag" in rows[ids["whole"]]["canonicalBody"]
    for key, source in {
        "wrongguard": WHOLE.replace("if flag", "if x", 1),
        "wrongcompare": WHOLE.replace("x < y", "x < flag"),
        "wrongfield": WHOLE.replace("ready: flag", "ready: x"),
        "alias": WHOLE.replace("left: "+LEFT, "left: &x"),
        "statement": WHOLE.replace("if flag {", "if flag { let saved = x;", 1),
        "missing": WHOLE.replace("left: "+LEFT+", ", ""),
        "wrongpin": WHOLE.replace("PART", "b"*64, 1),
        "duplicate": WHOLE.replace("right:", "left:"),
        "swapped": WHOLE.replace("left:", "other:").replace("right:", "left:").replace("other:", "right:"),
        "overflow": EDGE.replace("-9223372036854775808i64", "-9223372036854775809i64"),
        "call": MEMBERS.replace("amount: x", "amount: amount()"),
        "arithmetic": WHOLE.replace("total: x", "total: x + 1i64"),
    }.items():
        apply(client, ws, key, ops(ids, PACKAGE, key, source)[:1], succeeds=False)
        assert client.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    changed = apply(client, ws, "flip", ops(ids, PACKAGE, "flip", WHOLE.replace("x < y", "x > y"))[:1])
    assert changed["identities"]["flip"] != ids["whole"]
    print("pins", ids, flush=True)
    return pub, rows, ids


def negatives(client):
    for name, text, path in [
        ("rootbad", WHOLE.replace("5i64", "6i64"), []),
        ("childbad", WHOLE.replace("x >= 0i64", "x < 0i64"), ["right"]),
        ("fieldbad", MEMBERS.replace("if flag", "if x < y"), ["extra"]),
    ]:
        base = layout(client, name)
        ws = apply(client, base, "bad", ops(base["identities"], name, "test", text))
        outcome = client.call("verify_workspace", scope(ws))
        assert not outcome["report"]["ok"], outcome
        rows = outcome["report"]["report"]["state_construction_checks"]
        assert len(rows) == 7 and sum(r["status"] == "VERIFIED" for r in rows) == 6
        bad, = [r for r in rows if r["status"] == "REJECTED"]
        assert bad["component_path"] == path, bad
        state, args = bad["state"], bad["arguments"]
        if name == "rootbad":
            assert state["left.amount"] == 6 and args["flag"] and args["x"] >= args["y"]
        elif name == "childbad":
            assert state["amount"] == args["x"] < 0 and args["flag"]
        else:
            assert not state["ready"] and not args["flag"] and args["x"] < args["y"]
        client.call("commit_workspace", scope(ws), succeeds=False)
    for node in ("part", "pair"):
        name = "nocopy" + node
        ws = layout(client, name, node)
        error = apply(client, ws, "bad", ops(ws["identities"], name, "test", WHOLE), succeeds=False)
        assert "copyable" in error["message"], error


def native(client, root):
    for level in (0, 3):
        built = client.call("build_package", dict(package_name=PACKAGE, target="linux-x86_64", optimize=bool(level)))
        code = """
fn main() {
    let numbers = [i64::MIN, i64::MIN+1, -128, -2, -1, 0, 1, 5, 6, 127, i64::MAX-1, i64::MAX];
    for x in numbers { for y in numbers { for flag in [true, false] {
        let first = (if x < y {1} else {5}, x.max(0), if flag {2} else {3}, x);
        let second = (0, 7, 9, y);
        let wrapped = llmlang_native::WRAP(x,y,flag);
        assert_eq!(wrapped.stamp, 0);
        for (pair, expected) in [
            (wrapped.item, if flag {first} else {second}),
            (llmlang_native::WHOLE(x,y,flag), if flag {first} else {second}),
            (llmlang_native::MEMBERS(x,y,flag), first),
            (llmlang_native::EDGE(x,y,flag), if x != i64::MIN && x < y {first} else {second}),
        ] {
            assert!(pair.left.ready && pair.right.ready && pair.extra.ready);
            assert_eq!((pair.left.amount,pair.right.amount,pair.extra.amount,pair.total),expected);
        }
    }}}
}
"""
        for key in CASES:
            code = code.replace("::"+key.upper()+"(", "::"+built["exports"][PACKAGE+"."+key]+"(")
        run_native_witness(root, built, level, PACKAGE, code)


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
            native(client, root)
            print(store, version, "restored, verified, executed O0 and O3", flush=True)


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))
