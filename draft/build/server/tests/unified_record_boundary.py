"""Public whole-value inputs and independent results across exact selections."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_record_package import pin
from unified_invariant_constructor import (
    BODY, TARGET, apply, constructor, create, declarations, digest, public_function,
    run_native_witness, scope, session,
)
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_cycle_e2e import publish
from unified_component_joins_e2e import components, ops, WHOLE

IDENTITY = "{ return value; }"
FORWARD = "{ return points::passback(value); }"
CHANGE = "{ value.low = 17i64; value.high = 17i64; return value; }"


def function(base, package, name, source):
    ids = base["identities"]
    record = '{"struct_impl_hash":"' + ids.get("pair", ids.get("range")) + '"}'
    ops = public_function(package, name, f'(value: {record}) -> {record}', source)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def check(client, ws, caller, provider, nested=False):
    result = client.call("verify_workspace", scope(ws))
    assert result["report"]["ok"], result
    rows = result["report"]["report"]["state_mutation_checks"]
    checks = [r for r in rows if r["implementation_hash"] == caller]
    assert len(checks) == (14 if nested else 4), checks
    if nested:
        for boundary in ["whole_input", "whole_result"]:
            paths = [r["component_path"] for r in checks if r["check_boundary"] == boundary]
            assert sorted(paths) == [[], ["extra"], ["extra"], ["left"], ["left"], ["right"], ["right"]], paths
    assert {r["check_boundary"] for r in checks} == {"whole_input", "whole_result"}
    for r in checks:
        assert r["status"] == "VERIFIED" and r["writes"] == []
        assert r.get("callee_impl_hash") == provider
    return checks


def nested(client):
    for key in ("part", "pair"):
        name = "linear" + key
        base = apply(client, create(client, name), "base", components(name, key))
        # A single whole return transfers the owner. Using the source
        # again after an assignment would require a forbidden copy.
        apply(client, base, "copy", function(base, name, "duplicate",
              "{ let moved = value; return value; }"), succeeds=False)
        moved = apply(client, base, "move", function(base, name, "keep", IDENTITY))
        evidence = check(client, moved, moved["identities"]["keep"], None, True)
        assert all(r["immutable_exits"]["owner"] == 0 for r in evidence)
    rows = components("records")
    base = apply(client, create(client, "records"), "base", rows)
    identity = function(base, "records", "passback", IDENTITY)
    provider = apply(client, base, "identity", identity + ops(base["identities"], "records", "make", WHOLE))
    target = provider["identities"]["passback"]
    check(client, provider, target, None, True)
    source = FORWARD.replace("points", "records")
    direct = apply(client, provider, "direct", function(base, "records", "direct", source))
    check(client, direct, direct["identities"]["direct"], target, True)
    first = publish(client, direct)
    imported = [r for r in rows if r["op"] != "bind_structure" and not r.get("id","").startswith("holder")]
    requirement = dict(identity[1], public_contract=local("plain"))
    retained = apply(client, create(client, "copies"), "require",
                     imported + [dict(pin(first["version_hash"]), library="records"), requirement])
    wrap = function(retained, "copies", "wrap", source)
    ws = apply(client, retained, "caller", ops(base["identities"], "copies", "make", WHOLE) + wrap)
    check(client, ws, ws["identities"]["wrap"], target, True)
    second = publish(client, ws)
    return [(first, "direct", direct["identities"]["direct"], base),
            (second, "wrap", ws["identities"]["wrap"], retained)], target


def reject_bad_provider(client):
    rows = declarations("bad")
    rows[2]["copy_policy"] = "copyable"
    base = apply(client, create(client, "bad"), "base", rows)
    broken = function(base, "bad", "passback", CHANGE.replace("high = 17", "high = 18"))
    ws = apply(client, base, "broken", broken)
    target = ws["identities"]["passback"]
    ws = apply(client, ws, "call", function(base, "bad", "direct", FORWARD.replace("points", "bad")))
    result = client.call("verify_workspace", scope(ws))
    assert not result["report"]["ok"]
    checks = result["report"]["report"]["state_mutation_checks"]
    bad, = [c for c in checks if c["status"] == "REJECTED"]
    assert bad["implementation_hash"] == target and bad["check_boundary"] == "operation_exit", bad
    assert sum(c["status"] == "VERIFIED" and c.get("callee_impl_hash") == target for c in checks) == 4
    client.call("commit_workspace", scope(ws), succeeds=False)


def author(client):
    rows = declarations("points")
    rows[2]["copy_policy"] = "copyable"
    base = apply(client, create(client, "points"), "base", rows)
    binding = dict(op="bind_structure", name="points.Range", structure=base["identities"]["range"],
                   expected_structure=None, **TARGET)
    forbidden = apply(client, create(client, "affine"), "base", declarations("affine"))
    refused = apply(client, forbidden, "copy", function(forbidden, "affine", "keep", IDENTITY), succeeds=False)
    assert "missing unique Linux parent layout" in refused["message"], refused
    selected = dict(binding, name="affine.Range", structure=forbidden["identities"]["range"])
    selected_ws = apply(client, forbidden, "select", [selected])
    moved = apply(client, selected_ws, "move", function(forbidden, "affine", "keep", IDENTITY))
    evidence = check(client, moved, moved["identities"]["keep"], None)
    assert all(r["immutable_exits"]["owner"] == 0 for r in evidence)
    apply(client, moved, "duplicate", function(forbidden, "affine", "duplicate",
          "{ let moved = value; return value; }"), succeeds=False)
    identity = function(base, "points", "passback", IDENTITY)
    provider = apply(client, base, "identity", [binding] + identity + constructor(base, "points", BODY))
    target = provider["identities"]["passback"]
    check(client, provider, target, None)
    direct = apply(client, provider, "direct", function(base, "points", "direct", FORWARD))
    check(client, direct, direct["identities"]["direct"], target)
    for key, source in {
        "alias": FORWARD.replace("(value)", "(value, value)"),
        "borrow": FORWARD.replace("(value)", "(&value)"),
        "missing": FORWARD.replace("passback", "missing"),
        "field": FORWARD.replace("(value)", "(value.low)"),
    }.items():
        apply(client, direct, key, function(base, "points", key, source), succeeds=False)
    change = function(base, "points", "rewrite", CHANGE)
    revised = apply(client, direct, "rewrite", change)
    alternative = function(base, "points", "alternative", FORWARD.replace("passback", "rewrite"))
    both = apply(client, revised, "alternative", alternative)
    check(client, both, both["identities"]["alternative"], revised["identities"]["rewrite"])
    first = publish(client, both)
    consumer = create(client, "consumer")
    require = dict(identity[1], public_contract=local("plain"))
    for key, wrong in [("nolayout", rows[:-1]), ("notype", rows[:-2])]:
        apply(client, consumer, key, wrong + [pin(first["version_hash"]), require], succeeds=False)
    apply(client, consumer, "stale", rows + [pin("f"*64), require], succeeds=False)
    wrong_abi = dict(rows[3], target_abi_profile=dict(abi="linux-i686-sysv", version=1))
    apply(client, consumer, "abi", rows[:3] + [wrong_abi, rows[4], pin(first["version_hash"]), require], succeeds=False)
    stronger = dict(op="put_contract", id="stronger", rules=[dict(kind="ensures", predicate="result == 0")])
    apply(client, consumer, "promise", rows + [pin(first["version_hash"]), stronger,
          dict(require, public_contract=local("stronger"))], succeeds=False)
    retained = apply(client, consumer, "require", rows + [pin(first["version_hash"]), require])
    wrap = function(retained, "consumer", "wrap", FORWARD)
    draft = apply(client, retained, "caller", constructor(retained, "consumer", BODY) + wrap)
    check(client, draft, draft["identities"]["wrap"], target)
    second = publish(client, draft)
    return [(first, "direct", direct["identities"]["direct"], base),
            (second, "wrap", draft["identities"]["wrap"], retained)], target


def replay(client, work, packages, target, composed=False):
    for package, name, caller, base in packages:
        owner = package["package_name"]
        assert client.call("import_package", {"path": str(work / owner / "checkout" / owner)})["version_hash"] == package["version_hash"]
        raw = client.call("inspect_spg", dict(package_name=owner, mode="raw", include_record_graph=True))
        ws = client.call("open_workspace", dict(package_name=owner))
        check(client, ws, caller, target, composed)
        for key, impl in [(name, caller)] + ([("passback", target)] if name == "direct" else []):
            row = raw["tables"]["functions"][impl]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            assert impl == digest("llmlang-implementation/v2", dict(function_signature_hash=row["functionSignatureHash"],
                body_hash=row["bodyHash"], provided_contract_hash=base["identities"]["plain"], **TARGET))
            edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
                     if e["source"]["key"] == impl}
            ids = base["identities"]
            expected = {("ProvidedContract", ids["plain"]), ("Signature", row["functionSignatureHash"]),
                        ("Structure", ids["pair" if composed else "range"])}
            if key != "passback":
                expected.update({("RequiredContract", ids["plain"]),
                                 ("StructureType", ids["pairtype" if composed else "type"])})
                if key == "direct":
                    expected.add(("Callee", target))
                else:
                    expected.update({("Import", packages[0][0]["package_name"] + ":native_package"),
                                     ("Interface", ids["passback_api"])})
            assert edges == expected, (edges, expected)
            if composed:
                assert any(e["source"]["key"] == ids["pair"] and e["target"]["key"] == ids["part"]
                           for e in raw["record_graph"]["edges"])
            print(owner, key, impl, flush=True)
            assert "value" in row["canonicalBody"]
            ws = apply(client, ws, "again_" + key, function(base, owner, key, row["canonicalBody"])[:1])
            assert ws["identities"][key] == impl
        if owner == "points":
            replacement = function(base, owner, "passback", CHANGE)
            replacement[2]["expected_implementation"] = target
            failure = apply(client, ws, "replace", replacement, succeeds=False)
            assert "no longer matches selected provider" in failure["message"], failure
        for level in (0, 3):
            built = client.call("build_package", dict(package_name=owner, target="linux-x86_64", optimize=bool(level)))
            make, call = (built["exports"][owner+"."+key] for key in ["make", name])
            if composed:
                run_native_witness(work, built, level, owner, f"""
fn main() {{
    for x in [i64::MIN, -1, 0, 42, i64::MAX] {{ for flag in [true,false] {{
        let p = llmlang_native::{make}(x,0,flag);
        let q = llmlang_native::{call}(p);
        let expected = if flag {{(if x < 0 {{1}} else {{5}}, x.max(0), 2, x)}} else {{(0,7,9,0)}};
        assert!(q.left.ready && q.right.ready && q.extra.ready);
        assert_eq!((q.left.amount,q.right.amount,q.extra.amount,q.total), expected);
    }} }}
}}""")
                continue
            extra = ""
            if owner == "points":
                alt = built["exports"]["points.alternative"]
                extra = f"let r = llmlang_native::{alt}(p); assert_eq!((r.low,r.high,r.tag,r.ready),(17,17,i8::MIN,true));"
            run_native_witness(work, built, level, owner, f"""
fn main() {{
    for x in [i64::MIN, -1, 0, 42, i64::MAX] {{
        let p = llmlang_native::{make}(x,0);
        let q = llmlang_native::{call}(p);
        assert_eq!((q.low,q.high,q.tag,q.ready),(x,x,i8::MIN,true));
        {extra}
        assert_eq!((p.low,p.high),(x,x));
    }}
}}""")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        work = Path(directory)
        server = Path(sys.argv[1]).resolve()
        with session(server, work / "author") as client:
            compound, other = nested(client)
            packages, target = author(client)
            for package, *_ in packages + compound:
                clean_git_package(work / package["package_name"], package)
        for store in ("file", "sqlite"):
            with session(server, work / store, store) as client:
                reject_bad_provider(client)
                replay(client, work, compound, other, True)
                replay(client, work, packages, target)
