"""Mixed fixed-width choices, signed boundaries and exact component controls."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from unified_record_values_e2e import (
    ABI, TARGET, apply, clean_git_package, create, digest, field, local, public_function,
    publish, run_native_witness, scope, session,
)
from unified_parent_record import declaration, factory

PACKAGE = "extrema"
FIELDS = dict(low="I64", high="I64", tiny="I8", short="I16", code="I32",
              tag="U8", mask="U64", ready="Bool", mark="Bool")
START = """{
    let first = Record_PIN {
        low: x, high: x, tiny: -128i8, short: -32768i16, code: -2147483648i32,
        tag: tag, mask: 18446744073709551615u64, ready: true, mark: flag
    };
    let copy = first;
"""
ORDER = START + """
    let selected = if copy.low <= y {
        Record_PIN { high: y, low: first.low, tiny: copy.tiny, short: first.short,
            code: first.code, tag: first.tag, mask: first.mask, ready: first.ready, mark: copy.mark }
    } else {
        Record_PIN { low: y, high: x, tiny: 127i8, short: 32767i16,
            code: 2147483647i32, tag: 255u8, mask: 0u64, ready: true, mark: false }
    };
    return selected;
}"""
FLAGS = START + """
    let negative = if x < 0i64 { true } else { false };
    let small = if negative { -1i8 } else { 1i8 };
    let floor = if flag { -9223372036854775808i64 } else { x };
    return if copy.mark {
        Record_PIN { low: floor, high: 9223372036854775807i64, tiny: small, short: -1i16,
            code: -42i32, tag: tag, mask: 1u64, ready: true, mark: negative }
    } else { first };
}"""
GUARD = START + """
    let point = if x >= 0i64 { first } else if x == -1i64 {
        Record_PIN { low: -1i64, high: x, tiny: -2i8, short: -2i16, code: -2i32,
            tag: 0u8, mask: 2u64, ready: true, mark: true }
    } else { copy };
    return point;
}"""
CASES = dict(ordered=ORDER, flags=FLAGS, guarded=GUARD)


def layout(client, name, policy="copyable"):
    shape = {"fields": [dict(path=[key], type=ty) for key, ty in FIELDS.items()]}
    rules = [dict(kind="invariant", check_boundary="operation_exit",
                  predicate=dict(op="binary", operator="le", left=field("low"), right=field("high"))),
             dict(kind="invariant", check_boundary="write", predicate=field("ready"))]
    return apply(client, create(client, name), "layout", [
        dict(op="put_contract", id="plain", rules=[]),
        dict(op="put_state_contract", id="state", kind="structure",
             state_signature=dict(roles=[dict(name="self", shape=shape)]), rules=rules),
        dict(op="put_structure", id="range", name=name+".Range", parents=[], copy_policy=policy,
             fields=[dict(name=k, type=t) for k, t in FIELDS.items()], contract_hash=local("state")),
        dict(op="put_structure_layout", id="layout", structure=local("range"), target_abi_profile=ABI, fields=[]),
        dict(op="put_structure_type", id="type", layout=local("layout")),
    ])


def ops(ids, name, key, text):
    pin = ids["range"]
    sig = f'(x: I64, y: I64, flag: Bool, tag: U8) -> {{"struct_impl_hash":"{pin}"}}'
    items = public_function(name, key, sig, text.replace("PIN", pin))
    items[0]["provided_contract"] = items[1]["public_contract"] = ids["plain"]
    items[0].update(TARGET)
    items[2].update(TARGET)
    return items


def verify(client, ws, ids):
    result = client.call("verify_workspace", scope(ws))
    assert result["report"]["ok"], result
    checks = result["report"]["report"]["state_construction_checks"]
    assert len(checks) == 2 * len(CASES) and all(c["status"] == "VERIFIED" for c in checks)
    assert {c["implementation_hash"] for c in checks} == {ids[k] for k in CASES}
    assert all((c["type_hash"], c["layout_hash"], c["contract_hash"]) ==
               (ids["type"], ids["layout"], ids["state"]) for c in checks)
    return checks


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
        assert row["semanticBody"]["body"]["result"] == "Record_" + ids["type"]
        edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
                 if e["source"]["key"] == pin}
        assert edges == {("Signature", row["functionSignatureHash"]), ("ProvidedContract", ids["plain"]),
                         ("StructureType", ids["type"])}
        ws = apply(client, ws, "again_" + key, ops(ids, PACKAGE, key, row["canonicalBody"])[:1])
        assert ws["identities"][key] == pin
    assert "let selected" in rows[ids["ordered"]]["canonicalBody"]
    print("pins", ids["range"], ids["type"], ids["layout"], ids["state"], flush=True)
    for key, text in {
        "low": FLAGS.replace("-9223372036854775808", "-9223372036854775809"),
        "high": FLAGS.replace("9223372036854775807", "9223372036854775808"),
        "tiny": ORDER.replace("-128i8", "-129i8"),
        "short": ORDER.replace("32767i16", "32768i16"),
        "code": ORDER.replace("-2147483648i32", "-2147483649i32"),
        "unsigned": ORDER.replace("255u8", "-1u8"),
        "sign": FLAGS.replace("-1i8", "1u8"),
        "bool": FLAGS.replace("if flag", "if tag"),
        "compare": ORDER.replace("copy.low <= y", "copy.low <= tag"),
        "boolorder": ORDER.replace("copy.low <= y", "flag < true"),
        "missing": ORDER.replace("code: first.code,", ""),
        "duplicate": ORDER.replace("code: first.code", "tag: tag"),
        "wrong": ORDER.replace("first.code", "first.unknown"),
        "wrongpin": ORDER.replace("PIN", "b"*64, 1),
        "mutable": ORDER.replace("let first", "let mut first"),
        "borrow": ORDER.replace("= first;", "= &first;"),
        "statement": ORDER.replace("<= y {", "<= y { let z = x;"),
        "arithmetic": ORDER.replace("high: y", "high: y + 1i64"),
    }.items():
        apply(client, ws, key, ops(ids, PACKAGE, key, text)[:1], succeeds=False)
        assert client.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    for key, source, same in [("rename", ORDER.replace("selected", "snapshot"), True),
                              ("guard", ORDER.replace("<=", ">"), False)]:
        ws = apply(client, ws, key, ops(ids, PACKAGE, key, source)[:1])
        assert (ws["identities"][key] == ids["ordered"]) == same
    return pub, rows, ids


def negatives(client):
    for name, text in [
        ("reverse", ORDER.replace("<= y", "> y")),
        ("discard", GUARD.replace("ready: true, mark: true", "ready: false, mark: true")
                         .replace("return point;", "return first;")),
        ("extreme", FLAGS.replace("high: 9223372036854775807i64", "high: -9223372036854775808i64")
                         .replace("low: floor", "low: -1i64")),
    ]:
        base = layout(client, name)
        ws = apply(client, base, "bad", ops(base["identities"], name, "test", text))
        result = client.call("verify_workspace", scope(ws))
        assert not result["report"]["ok"], result
        rows = result["report"]["report"]["state_construction_checks"]
        bad, = [r for r in rows if r["status"] == "REJECTED"]
        assert len(rows) == 2 and any(r["status"] == "VERIFIED" for r in rows)
        state, args = bad["state"], bad["arguments"]
        if name == "discard":
            assert args["x"] == -1 and state["ready"] is False and state["code"] == -2, bad
        else:
            assert state["low"] > state["high"] and state["ready"] is True, bad
            if name == "extreme":
                assert args["flag"] is True and state["high"] == -(1 << 63)
        client.call("commit_workspace", scope(ws), succeeds=False)
    base = layout(client, "nocopy", "forbidden")
    error = apply(client, base, "bad", ops(base["identities"], "nocopy", "test", ORDER), succeeds=False)
    assert "copyable layout" in error["message"], error
    base = layout(client, "unsigned")
    items = ops(base["identities"], "unsigned", "test", ORDER)
    items[0]["provided_contract"] = items[1]["public_contract"] = local("mapping")
    result = apply(client, base, "bad", [dict(op="put_contract", id="mapping", rules=[
        dict(kind="ensures", predicate="record_result(low = x, high = y)")]), *items], succeeds=False)
    assert "record_result requires fixed integer" in result["message"], result


def component_controls(client):
    # Endianness is configurable only for the unsigned member. A name
    # alone may not choose between the two registered mixed layouts.
    ambiguous = declaration("ambiguous", "part", "amount")
    ambiguous[1].pop("contract_hash")
    ambiguous[1]["copy_policy"] = "copyable"
    ambiguous[1]["fields"][0]["type"] = "I16"
    ambiguous[1]["fields"].append(dict(name="mask", type="U16"))
    other = dict(ambiguous[2], id="otherlayout",
                 fields=[{"name": "mask", "options": [{"byte_order": "be"}]}])
    failure = apply(client, create(client, "ambiguous"), "two-types", [
        *ambiguous[:4], other, dict(ambiguous[3], id="other", layout=local("otherlayout")),
        ambiguous[-1],
    ], succeeds=False)
    assert "one exact registered layout" in failure["message"], failure
    for owner, left in [("parts", 4), ("badpart", -1)]:
        parent = declaration(owner, "part", "amount")
        root = declaration(owner, "pair", "total", [("left", "part"), ("right", "part")])
        parent[1]["copy_policy"] = root[1]["copy_policy"] = "copyable"
        ws = apply(client, create(client, owner), "layout", [
            dict(op="put_contract", id="plain", rules=[]), *parent, *root])
        ids = ws["identities"]
        if owner == "parts":
            alt = factory(owner, ids)
            text = alt[0]["canonical_body"]
            alt[0]["canonical_body"] = "{ return if true " + text + " else " + text + "; }"
            err = apply(client, ws, "choice", alt, succeeds=False)
            assert "expected one complete parent record initializer" in err["message"], err
            err = apply(client, ws, "ambiguous",
                        factory(owner, ids, reverse=True), succeeds=False)
            assert "declaration order" in err["message"]
        ws = apply(client, ws, "make", factory(owner, ids, left=left))
        result = client.call("verify_workspace", scope(ws))
        rows = result["report"]["report"]["state_construction_checks"]
        assert {tuple(c["component_path"]) for c in rows} == {(), ("left",), ("right",)}
        for row in rows:
            key = "part" if row["component_path"] else "pair"
            assert (row["type_hash"], row["layout_hash"], row["contract_hash"]) == (
                ids[key+"type"], ids[key+"layout"], ids[key+"rules"])
            assert row["root_type_hash"] == ids["pairtype"]
            expected = "REJECTED" if left < 0 and row["component_path"] == ["left"] else "VERIFIED"
            assert row["status"] == expected, row
        client.call("commit_workspace", scope(ws), succeeds=left >= 0)


def native(client, root):
    for level in (0, 3):
        built = client.call("build_package", dict(package_name=PACKAGE, target="linux-x86_64", optimize=bool(level)))
        code = """
fn main() {
    let numbers = [i64::MIN, i64::MIN+1, -32769, -128, -2, -1, 0, 1, 127, 32768, i64::MAX-1, i64::MAX];
    for x in numbers { for y in numbers { for flag in [true, false] { for tag in 0..=255u8 {
        let p = llmlang_native::ORDERED(x,y,flag,tag);
        assert_eq!((p.low,p.high), (x.min(y),x.max(y)));
        let start = (i8::MIN,i16::MIN,i32::MIN,tag,u64::MAX,true,flag);
        assert_eq!((p.tiny,p.short,p.code,p.tag,p.mask,p.ready,p.mark),
            if x<=y {start} else {(i8::MAX,i16::MAX,i32::MAX,255,0,true,false)});
        let q = llmlang_native::FLAGS(x,y,flag,tag);
        assert_eq!((q.low,q.high), if flag {(i64::MIN,i64::MAX)} else {(x,x)});
        assert_eq!((q.tiny,q.short,q.code,q.tag,q.mask,q.ready,q.mark),
            if flag {(if x<0 {-1} else {1},-1,-42,tag,1,true,x<0)} else {start});
        let r = llmlang_native::GUARDED(x,y,flag,tag);
        assert_eq!((r.low,r.high), (x,x));
        assert_eq!((r.tiny,r.short,r.code,r.tag,r.mask,r.ready,r.mark),
            if x == -1 {(-2,-2,-2,0,2,true,true)} else {start});
    }}}}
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
            component_controls(client)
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
