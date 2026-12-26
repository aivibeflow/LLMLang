"""Separate copyable argument occurrences, typed permutations and public results."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_record_relations import (
    TARGET, apply, clean_git_package, create, digest, exact, local, public_function, publish,
    query, rows, run_native_witness, scope, session,
)


def declarations(owner):
    defs = rows(owner)
    return defs + [
        dict(defs[2], id="other", name=owner+".Other", fields=list(reversed(defs[2]["fields"]))),
        dict(defs[3], id="other_layout", structure=local("other")),
        dict(defs[4], id="other_type", layout=local("other_layout")),
    ]


# Distinct fields and repeated occurrences matter. The first write is
# legal but cannot discharge the final public field mapping.
UPDATE = "{ p.low = q.low; p.low = x; p.high = x; p.tag = t; return p; }"
PICK = "{ return right; }"
MAPPED = "{ return points::update(x, a, q, t, b, y); }"
SELECT = "{ return points::pick(b, q, a); }"


def function(ids, owner, name, source):
    args = {
        "update": "x: U64, p: A, q: B, t: U8, other: A, y: U64",
        "pick": "left: A, extra: B, right: A",
        "make": "x: U64, t: U8",
        "extra": "x: U64, t: U8",
        "mapped": "q: B, b: A, y: U64, a: A, t: U8, x: U64",
        "select": "q: B, b: A, a: A",
    }
    signature = f'({args[name]}) -> ' + ("B" if name == "extra" else "A")
    for symbol, key in [("A", "range"), ("B", "other")]:
        signature = signature.replace(symbol, '{"struct_impl_hash":"' + ids[key] + '"}')
    ops = public_function(owner, name, signature, source)
    key = "mapping" if name in ("update","mapped") else "plain"
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids[key]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def factories(ids, owner):
    return function(ids, owner, "make", "{ Record_"+ids["range"]+" { low: x, high: x, tag: t } }") + \
        function(ids, owner, "extra", "{ Record_"+ids["other"]+" { tag: t, high: x, low: x } }")


def verify(c, ws, ids, providers, callers):
    outcome = c.call("verify_workspace", scope(ws))
    report = outcome["report"]["report"]
    assert outcome["report"]["ok"], str(report)[:2000]
    checks = report["state_mutation_checks"]
    for name, key, order, indices, result in [
        ("mapped", "update", [5,3,0,4,1,2], [0,1,3], 6),
        ("select", "pick", [1,0,2], [0,1,2], 3),
    ]:
        rows = [r for r in checks if r["implementation_hash"] == callers[name]]
        assert len(rows) == 4, rows
        assert all(r["status"] == "VERIFIED" and r["argument_slots"] == order
                   and r["callee_impl_hash"] == providers[key] for r in rows)
        inputs = [r for r in rows if r["check_boundary"] == "whole_input"]
        assert sorted(r["parameter_index"] for r in inputs) == indices
        output, = [r for r in rows if r["check_boundary"] == "whole_result"]
        assert output["parameter_index"] == result
        for r in rows:
            prefix = "other_" if r["parameter_index"] == 0 else ""
            assert (r["type_hash"],r["layout_hash"]) == (ids[prefix+"type"], ids[prefix+"layout"])
    results = report["record_result_checks"]
    proofs = [r for r in results if r["implementation_hash"] == callers["mapped"]]
    assert {r["kind"] for r in proofs} == {"body_conformance","public_refinement"}
    for proof in proofs:
        call = proof["public_result_call"]
        assert call["argument_slots"] == [5,3,0,4,1,2] and call["result_slot"] == 6
        assert call["type_hash"] == ids["type"] and call["layout_hash"] == ids["layout"]
        assert call["required_contract_hash"] == ids["mapping"] and call["callee_impl_hash"] == providers["update"]
    return checks, results


def author(c):
    defs = declarations("points")
    base = apply(c, create(c, "points"), "layout", defs)
    ids = base["identities"]
    bindings = [dict(op="bind_structure", name="points."+key.title(), structure=ids[key],
                     expected_structure=None, **TARGET) for key in ["range", "other"]]
    update = function(ids, "points", "update", UPDATE)
    pick = function(ids, "points", "pick", PICK)
    ws = apply(c, base, "providers", bindings + update + pick + factories(ids,"points"))
    providers = ws["identities"]
    print("providers", providers["update"], providers["pick"], flush=True)
    ws = apply(c, ws, "forward", function(ids,"points","mapped",MAPPED) + function(ids,"points","select",SELECT))
    direct = ws["identities"]
    verify(c, ws, ids, providers, direct)
    first = publish(c, ws)
    pin = dict(op="put_import", type="native_package", library="points", version=first["version_hash"])
    requires = [dict(update[1],public_contract=local("mapping")),dict(pick[1],public_contract=local("plain"))]
    consumer = create(c, "consumer")
    for key, changes in [
        ("stale", defs + [dict(pin, version="f"*64)] + requires),
        ("missinglayout", defs[:-1] + [pin] + requires),
        ("weakened", defs + [pin, dict(requires[0], public_contract=local("plain")), requires[1]]),
        ("wrongpin", defs + [pin, dict(requires[0], signature=requires[0]["signature"].replace(
            ids["other"], ids["range"])), requires[1]]),
    ]:
        apply(c, consumer, key, changes, succeeds=False)
    base = apply(c, consumer, "retain", defs + [pin] + requires)
    ws = apply(c, base, "forward", factories(ids,"consumer") + function(ids,"consumer","mapped",MAPPED) +
               function(ids,"consumer","select",SELECT))
    imported = ws["identities"]
    verify(c, ws, ids, providers, imported)
    second = publish(c,ws)
    return [(first,direct),(second,imported)], ids, providers


def native(c, work, owner):
    for level in (0, 3):
        built = c.call("build_package", dict(package_name=owner,target="linux-x86_64",optimize=bool(level)))
        make, extra, mapped, select = [built["exports"][owner+"."+key]
                                       for key in ("make","extra","mapped","select")]
        run_native_witness(work, built, level, owner, f"""
fn main() {{
    for x in [0u64, 1, 21, 1u64 << 63, u64::MAX] {{
        for t in [0u8, 13, u8::MAX] {{
            let a = llmlang_native::{make}(x, t);
            let z = (!x).wrapping_sub(3);
            let b = llmlang_native::{make}(z, t);
            let q = llmlang_native::{extra}(42, 7);
            let r = llmlang_native::{mapped}(q, b, x, a, !t, !x);
            assert_eq!((r.low,r.high,r.tag),(!x,!x,!t));
            let s = llmlang_native::{select}(q,b,a);
            let u = llmlang_native::{select}(q,a,b);
            assert_eq!((s.low,s.high,s.tag),(x,x,t));
            assert_eq!((u.low,u.high,u.tag),(z,z,t));
            assert_eq!((a.low,b.low,q.low),(x,z,42));
        }}
    }}
}}""")


def controls(c):
    for owner, claim in [
        ("arity","record_result(low = x, high = x)"),
        ("readrecord","record_result(low = q.low, high = q.low, tag = t)"),
    ]:
        defs = declarations(owner)
        defs[5]["rules"][0]["predicate"] = claim
        base = apply(c, create(c, owner), "layout", defs)
        ws = apply(c,base,"invalid",function(base["identities"],owner,"update",UPDATE))
        error = c.call("verify_workspace", scope(ws), succeeds=False)
        assert "record_result" in error["message"], error
        c.call("commit_workspace", scope(ws), succeeds=False)
    for owner, body, source, fault in [
        ("badprovider", UPDATE.replace("low = x","low = y").replace("high = x","high = y"), MAPPED, "update"),
        ("badorder", UPDATE, MAPPED.replace("x, a, q, t, b, y","y, a, q, t, b, x"), "mapped"),
        ("badstate", UPDATE.replace("high = x", "high = y"), MAPPED, "state"),
        ("linear", UPDATE, MAPPED, "copy"),
    ]:
        defs = declarations(owner)
        if fault == "copy":
            defs[6]["copy_policy"] = "forbidden"
        base = apply(c, create(c, owner), "layout", defs)
        ids = base["identities"]
        provider = function(ids,owner,"update",body)
        if fault == "copy":
            result = apply(c,base,"copy",provider,succeeds=False)
            assert "copyable" in result["message"], result
            continue
        ws = apply(c,base,"provider",provider)
        target = ws["identities"]["update"]
        ws = apply(c,ws,"call",function(ids,owner,"mapped",source.replace("points",owner)))
        caller = ws["identities"]["mapped"]
        outcome = c.call("verify_workspace", scope(ws))
        assert not outcome["report"]["ok"]
        report = outcome["report"]["report"]
        bad = [r for r in report["record_result_checks"] if r["status"] == "REJECTED"]
        assert bad and all(r["implementation_hash"] == (caller if fault == "mapped" else target)
                           and r["arguments"]["x"] != r["arguments"]["y"] for r in bad), bad
        states = [r for r in report["state_mutation_checks"] if r["status"] == "REJECTED"]
        assert bool(states) == (fault == "state"), states
        if states:
            assert all(r["parameter_index"] == 1 and r["implementation_hash"] == target for r in states)
        c.call("commit_workspace", scope(ws), succeeds=False)


def replay(c, work, packages, ids, providers):
    controls(c)
    for pub, callers in packages:
        owner = pub["package_name"]
        restored = c.call("import_package", dict(path=str(work / owner / "checkout" / owner)))
        assert restored["version_hash"] == pub["version_hash"]
        raw = c.call("inspect_spg", dict(package_name=owner,mode="raw",include_record_graph=True))
        ws = c.call("open_workspace", dict(package_name=owner))
        assert verify(c, ws, ids, providers, callers) == verify(c, ws, ids, providers, callers)
        a = exact({"struct_impl_hash":ids["range"]})
        b = exact({"struct_impl_hash":ids["other"]})
        for key, params in [("select",[a,b,a]), ("mapped",[a,b,exact("U64"),a,exact("U64"),exact("U8")])]:
            matches = query(c, scope(ws), params, runtime_profile="auto")["matches"]
            assert callers[key] in {r["impl_hash"] for r in matches}, (key,matches)
            missing = query(c, scope(ws), params[1:], runtime_profile="auto")["matches"]
            assert callers[key] not in {r["impl_hash"] for r in missing}
        for key, provider, contract in [("mapped","update","mapping"), ("select","pick","plain")]:
            impl = callers[key]
            row = raw["tables"]["functions"][impl]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            assert impl == digest("llmlang-implementation/v2", dict(function_signature_hash=row["functionSignatureHash"],
                body_hash=row["bodyHash"], provided_contract_hash=ids[contract], **TARGET))
            edges = {(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"]
                     if e["source"]["key"] == impl}
            expected = {("Structure", ids[name]) for name in ("range","other")}
            expected.update({("StructureType", ids[name]) for name in ("type","other_type")})
            expected.update({("RequiredContract",ids[contract]),("ProvidedContract",ids[contract])})
            expected.add(("Callee",providers[provider]) if owner == "points" else ("Interface",providers[provider+"_api"]))
            assert expected <= edges, (expected,edges)
            print(owner, key, impl, row["bodyHash"], flush=True)
            ws = apply(c, ws, "again_"+key, function(ids,owner,key,row["canonicalBody"])[:1])
            assert ws["identities"][key] == impl
        for key, source in [
            ("alias", SELECT.replace("q, a","q, b")),
            ("different", SELECT.replace("b, q","q, b")),
            ("loan", SELECT.replace("b, q","&b, q")),
            ("missing", SELECT.replace("q, a","q")),
        ]:
            apply(c, ws, key, function(ids,owner,"select",source)[:1], succeeds=False)
        swapped = function(ids,owner,"select",SELECT.replace("b, q, a", "a, q, b"))
        different = apply(c, ws, "permutation", swapped[:1])
        assert different["identities"]["select"] != callers["select"]
        native(c,work,owner)


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        work = Path(directory)
        server = Path(sys.argv[1]).resolve()
        with session(server, work / "author") as client:
            packages, ids, providers = author(client)
            for package, _ in packages:
                clean_git_package(work / package["package_name"], package)
        for store in ("file","sqlite"):
            with session(server, work / store, store) as client:
                replay(client, work, packages, ids, providers)
