"""Distinct physical parent occurrences and ordered child copies over HTTP MCP."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_parent_record import declaration, invariant
from unified_record_multiplicity import (
    TARGET, apply, clean_git_package, create, digest, local, public_function, publish,
    run_native_witness, scope, session,
)


def definitions(owner, linear=False):
    base = declaration(owner, "base", "id")
    pos = declaration(owner, "positive", "amount", [("base","base")])
    neg = declaration(owner, "negative", "amount", [("base","base")])
    neg[0] = invariant("negativerules", ["amount"], "le")
    neg[0]["rules"][0]["check_boundary"] = "write"
    pair = declaration(owner, "pair", "total", [
        ("left", "positive"), ("right", "negative"), ("other", "positive")])
    pair[0] = invariant("pairrules", ["left", "amount"], "le")
    pair[0]["rules"][0]["predicate"]["right"]["value"] = 5
    for group in [base, pos, neg, pair]:
        if not linear:
            group[1]["copy_policy"] = "copyable"
    return [dict(op="put_contract", id="plain", rules=[]), *base, *pos, *neg, *pair]


SOURCE = {
    "make": ("(flag: Bool) -> C", """{ if flag {
        Record_C { left: Record_P { base: Record_B { id: 30i64 }, amount: 1i64 }, right: Record_N { base: Record_B { id: 31i64 }, amount: -3i64 },
                   other: Record_P { base: Record_B { id: 32i64 }, amount: 9i64 }, total: 11i64 }
    } else {
        Record_C { left: Record_P { base: Record_B { id: 33i64 }, amount: 5i64 }, right: Record_N { base: Record_B { id: 34i64 }, amount: -7i64 },
                   other: Record_P { base: Record_B { id: 35i64 }, amount: 8i64 }, total: 22i64 }
    } }"""),
    "first": ("(child: C) -> I64", "{ return child.left.base.id; }"),
    "last": ("(child: C) -> I64", "{ return child.other.base.id; }"),
    "middle": ("(child: C) -> I64", "{ return child.right.base.id; }"),
    "read": ("(child: C) -> I64", "{ return child.right.amount; }"),
    "pick": ("(first: C, second: C) -> C", "{ return second; }"),
    "choose": ("(a: C, b: C, flag: Bool) -> C",
               "{ if flag { return family::pick(b, a); } return family::pick(a, b); }"),
    "swap": ("(a: C, b: C) -> C", "{ return family::pick(b, a); }"),
}
TYPES = {"B":"base", "C":"pair", "P":"positive", "N":"negative"}
PATHS = {"left.base":"base", "right.base":"base", "other.base":"base", "":"pair", "left":"positive", "other":"positive", "right":"negative"}


def function(ids, owner, name, source=None):
    signature, body = SOURCE[name]
    body = source or body
    for letter, key in TYPES.items():
        if letter != "B":
            signature = signature.replace(letter, '{"struct_impl_hash":"' + ids[key] + '"}')
        body = body.replace("Record_"+letter, "Record_"+ids[key])
    ops = public_function(owner, name, signature, body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def verify(c, ws, ids, functions, provider):
    result = c.call("verify_workspace", scope(ws))
    assert result["report"]["ok"], str(result)[:2000]
    checks = result["report"]["report"]["state_mutation_checks"]
    for name in ("pick","swap"):
        if name not in functions:
            continue
        rows = [r for r in checks if r["implementation_hash"] == functions[name]]
        inputs = [(i,p) for i in range(2) for p in PATHS]
        outputs = [(1 if name == "pick" else 2,p) for p in PATHS]
        for boundary, expected in [("whole_input",inputs), ("whole_result",outputs)]:
            got = [(r["parameter_index"], ".".join(r["component_path"])) for r in rows
                   if r["check_boundary"] == boundary]
            assert sorted(got) == sorted(expected), (name,got,expected)
        for r in rows:
            key = PATHS[".".join(r["component_path"])]
            assert r["declared_boundary"] == ("write" if key == "negative" else "operation_exit")
            assert (r["status"],r["type_hash"],r["layout_hash"],r["contract_hash"]) == (
                "VERIFIED",ids[key+"type"],ids[key+"layout"],ids[key+"rules"])
            if name == "swap":
                assert r["argument_slots"] == [1,0] and r["callee_impl_hash"] == provider
    guarded = [r for r in checks if r["implementation_hash"] == functions["choose"]]
    assert len(guarded) == 42
    for flag in (True,False):
        arm = [r for r in guarded if r["guard_value"] is flag]
        assert len(arm) == 21
        assert all(r["status"] == "VERIFIED" and r["callee_impl_hash"] == provider
                   and r["argument_slots"] == ([1,0] if flag else [0,1]) for r in arm)
        assert sorted((r["parameter_index"],".".join(r["component_path"])) for r in arm) == [
            (slot,path) for slot in range(3) for path in sorted(PATHS)]
    return checks


def author(c):
    defs = definitions("family")
    base = apply(c, create(c,"family"), "defs", defs)
    ids = base["identities"]
    ws, functions = base, {}
    for name in SOURCE:
        ws = apply(c,ws,name,function(ids,"family",name))
        if name == "pick":
            ids["pick_interface"] = ws["identities"]["pick_api"]
        functions[name] = ws["identities"][name]
        print(name,functions[name],flush=True)
    assert functions["first"] != functions["last"]
    verify(c,ws,ids,functions,functions["pick"])
    first = publish(c,ws)
    defs = [op for op in defs if op["op"] != "bind_structure"]
    pin = dict(op="put_import",type="native_package",library="family",version=first["version_hash"])
    requirement = dict(function(ids,"family","pick")[1],public_contract=local("plain"))
    empty = create(c,"client")
    apply(c,empty,"stale",defs+[dict(pin,version="f"*64),requirement],succeeds=False)
    missing = [op for op in defs if op.get("id") != "negativetype"]
    apply(c,empty,"nolayout",missing+[pin,requirement],succeeds=False)
    ws = apply(c,empty,"retain",defs+[pin,requirement])
    imported = {}
    for name in ("make","first","last","middle","read","swap","choose"):
        ws = apply(c,ws,name,function(ids,"client",name))
        imported[name] = ws["identities"][name]
    verify(c,ws,ids,imported,functions["pick"])
    return [(first,functions),(publish(c,ws),imported)],ids



def controls(c):
    for owner, before, after, path in [
        ("wrongroot","amount: 5i64","amount: 6i64",[]), ("badleft","amount: 1i64","amount: -1i64",["left"]),
        ("badbase","id: 31i64","id: -1i64",["right","base"]),
        ("badright","-3i64","3i64",["right"]), ("badother","9i64","-9i64",["other"]),
    ]:
        base = apply(c,create(c,owner),"defs",definitions(owner))
        bad = SOURCE["make"][1].replace(before,after,1)
        ws = apply(c,base,"make",function(base["identities"],owner,"make",bad))
        result = c.call("verify_workspace",scope(ws))
        assert not result["report"]["ok"]
        checks = result["report"]["report"]["state_construction_checks"]
        assert len(checks) == 7
        failure, = [r for r in checks if r["status"] == "REJECTED"]
        assert failure["component_path"] == path
        assert c.call("commit_workspace",scope(ws),succeeds=False)["code"] == "VerificationFailed"
    base = apply(c,create(c,"linear"),"defs",definitions("linear",True))
    failure = apply(c,base,"pick",function(base["identities"],"linear","pick"),succeeds=False)
    assert "copyable" in failure["message"],failure


def native(c, work, owner):
    for level in (0,3):
        built = c.call("build_package", dict(package_name=owner,target="linux-x86_64",optimize=bool(level)))
        make, first, last, middle, read, swap, choose = [built["exports"][owner+"."+key]
            for key in ("make","first","last","middle","read","swap","choose")]
        run_native_witness(work,built,level,owner,f"""
fn main() {{
    for flag in [true,false] {{
        let expected = if flag {{ (1,-3,9,11) }} else {{ (5,-7,8,22) }};
        let a = llmlang_native::{make}(flag);
        let b = llmlang_native::{make}(!flag);
        let r = llmlang_native::{swap}(a,b);
        for take_a in [false,true] {{
            let s = llmlang_native::{choose}(a,b,take_a);
            let wanted = if flag == take_a {{ (1,-3,9,11) }} else {{ (5,-7,8,22) }};
            assert_eq!((s.left.amount,s.right.amount,s.other.amount,s.total),wanted);
        }}
        assert_eq!((r.left.amount,r.right.amount,r.other.amount,r.total),expected);
        let base = if flag {{ 30 }} else {{ 33 }};
        assert_eq!(llmlang_native::{first}(r),base);
        assert_eq!(llmlang_native::{middle}(r),base+1);
        assert_eq!(llmlang_native::{last}(r),base+2);
        assert_eq!(llmlang_native::{read}(a),expected.1);
        assert_eq!(std::mem::size_of_val(&a),56);
        let start = &a as *const _ as usize;
        assert_eq!(&a.left as *const _ as usize - start,0);
        assert_eq!(&a.right as *const _ as usize - start,16);
        assert_eq!(&a.other as *const _ as usize - start,32);
        assert_eq!(&a.total as *const _ as usize - start,48);
    }}
}}""")


def replay(c,work,packages,ids):
    provider = packages[0][1]
    for pub, functions in packages:
        owner = pub["package_name"]
        restored = c.call("import_package",dict(path=str(work/owner/"checkout"/owner)))
        assert restored["version_hash"] == pub["version_hash"]
        raw = c.call("inspect_spg",dict(package_name=owner,mode="raw",include_record_graph=True))
        ws = c.call("open_workspace",dict(package_name=owner))
        verify(c,ws,ids,functions,provider["pick"])
        for name, impl in functions.items():
            row = raw["tables"]["functions"][impl]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            assert impl == digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
                body_hash=row["bodyHash"],provided_contract_hash=ids["plain"],**TARGET))
            edges = {(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"]
                     if e["source"]["key"] == impl}
            assert {("Signature",row["functionSignatureHash"]),("ProvidedContract",ids["plain"]),
                    ("Structure",ids["pair"])} <= edges, (name,edges)
            if name in ("swap","choose"):
                assert ("RequiredContract",ids["plain"]) in edges
                if owner == "family":
                    assert ("Callee",provider["pick"]) in edges
                else:
                    assert ("Interface",ids["pick_interface"]) in edges
            ws = apply(c,ws,"again_"+name,function(ids,owner,name,row["canonicalBody"])[:1])
            assert ws["identities"][name] == impl
        for key, name, source in [
            ("ambiguous","read","{ return child.amount; }"),

            ("missing","first","{ return child.unknown; }"),
            ("wrong","first","{ return child.right.base.amount; }"),
            ("badarm","choose",SOURCE["choose"][1].replace("(b, a)", "(b, b)")),
            ("alias","swap","{ return family::pick(a, a); }"),
            ("reverse","make",SOURCE["make"][1].replace("left:","tmp:").replace("other:","left:").replace("tmp:","other:")),
            ("wrongtype","make",SOURCE["make"][1].replace("Record_N","Record_P")),
        ]:
            apply(c,ws,key,function(ids,owner,name,source)[:1],succeeds=False)
        for key, source in [("implicit","{ return child; }"), ("bare","{ return child.left; }")]:
            op = function(ids,owner,"first",source)[0]
            op["signature"] = op["signature"].replace("I64", '{"struct_impl_hash":"' + ids["positive"] + '"}')
            apply(c,ws,key,[op],succeeds=False)
        native(c,work,owner)


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        work = Path(directory)
        server = Path(sys.argv[1]).resolve()
        with session(server, work / "author") as client:
            packages, ids = author(client)

            for package, _ in packages:
                clean_git_package(work / package["package_name"], package)
        for store in ("file","sqlite"):
            with session(server, work / store, store) as client:
                replay(client,work,packages,ids)
                controls(client)
                print(store,"verified",flush=True)
