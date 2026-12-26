"""Immutable linear transfers and qualified borrowed reads through ordinary MCP."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys

from unified_multiple_parents import (
    PATHS, SOURCE, TARGET, apply, clean_git_package, create, definitions, digest, public_function,
    publish, run_native_witness, scope, session,
)

MAKE = "{ "+SOURCE["make"][1].split("if flag {",1)[1].split("} else {")[0]+" }"
CASES = {
    "make": ("() -> C", MAKE),
    "identity": ("(a: C) -> C", "{ return a; }"),
    "chain": ("(a: C, flag: Bool) -> C",
              "{ let b = a; if flag { return b; } let c = b; return c; }"),
    "carry": ("(a: S, b: C) -> C", "{ let out = b; return out; }"),
    "mixed": ("(a: S, b: C, flag: Bool) -> C",
              "{ if flag { return b; } let next = b; return next; }"),
    "choose": ("(a: S, b: S, flag: Bool) -> I64",
               "{ if flag { return b.other.base.id; } return a.left.base.id; }"),
    "selectid": ("(a: S, b: S) -> I64", "{ return b.right.base.id; }"),
    "give": ("(item: C, one: S, two: S, flag: Bool) -> C",
             "{ if flag { return family::relay(&*one, item, &*two); } family::relay(&*two, item, &*one) }"),
    "read": ("(one: S, two: S, flag: Bool) -> I64",
             "{ if flag { return family::selectid(&*one, &*two); } family::selectid(&*two, &*one) }"),
    "relay": ("(one: S, item: C, two: S) -> C", "{ return item; }"),
    "passback": ("(a: C) -> C", "{ family::identity(a) }"),
}
ORDER = ["make", "identity", "chain", "carry", "mixed", "choose", "selectid", "relay", "give", "read", "passback"]


def ops(ids, key, source=None, signature=None):
    proto, text = CASES[key]
    proto = signature or proto
    child = '{"struct_impl_hash":"'+ids["pair"]+'"}'
    shared = '{"borrow":"shared","type":'+child+'}'
    proto = proto.replace("C",child).replace("S",shared).replace("P",'{"struct_impl_hash":"'+ids["positive"]+'"}')
    text = source or text
    for name, part in [("C","pair"), ("P","positive"), ("N","negative"), ("B","base")]:
        text = text.replace("Record_"+name,"Record_"+ids[part])
    items = public_function("family",key,proto,text)
    items[0]["provided_contract"] = items[1]["public_contract"] = ids["plain"]
    items[0].update(TARGET)
    items[2].update(TARGET)
    return items


def verify(c, ws, ids):
    result = c.call("verify_workspace", scope(ws))["report"]
    assert result["ok"], str(result)[:1700]
    rows = result["report"]["state_mutation_checks"]
    for key in ORDER[1:]:
        checks = [r for r in rows if r["implementation_hash"] == ids[key]]
        assert checks and all(r["status"] == "VERIFIED" for r in checks), key
        for guard in ([True,False] if key in ("give","read") else [None]):
            arm = [r for r in checks if r.get("guard_value")==guard]
            flow = arm[0]["immutable_exits"]
            assert all(r["immutable_exits"] == flow for r in arm)
            count = len([t for t in flow["parameters"] if t!="Bool"])
            owner = {"carry":1, "mixed":1, "relay":1, "choose":None, "read":None, "selectid":None}.get(key,0)
            assert flow["owner"] == owner
            expected = [("whole_input",i,p) for i in range(count) for p in PATHS]
            if owner is not None:
                expected += [("whole_result",owner,p) for p in PATHS]
            actual = []
            for r in arm:
                path = ".".join(r["component_path"])
                assert r["struct_impl_hash"] == ids[PATHS[path]]
                assert r["layout_hash"] == ids[PATHS[path]+"layout"]
                assert r["root_struct_impl_hash"] == ids["pair"]
                actual.append((r["check_boundary"],r["parameter_index"],path))
            assert sorted(actual)==sorted(expected), (key,actual)
            if key=="chain":
                assert flow["moves"] == [[0,2],[2,3]]
                assert flow["origins"] == [dict(exit="early",transfer=2),dict(exit="normal",transfer=3)]
            if key=="choose":
                assert flow["origins"] == [dict(exit="early",borrow=1,path=["other","base","id"]),
                                            dict(exit="normal",borrow=0,path=["left","base","id"])]
            if key=="give":
                assert all(r["callee_impl_hash"]==ids["relay"] and r["argument_slots"]==(
                    [1,0,2] if guard else [2,0,1]) for r in arm)
            if key=="read":
                assert flow["origins"]==[dict(exit="normal",borrow=1 if guard else 0,path=["right","base","id"])]
    return rows


def author(c):
    ws = apply(c, create(c,"family"), "defs", definitions("family", True))
    ids = ws["identities"].copy()
    for key in ORDER:
        ws = apply(c, ws, key, ops(ids,key))
        ids[key] = ws["identities"][key]
        print(key,ids[key],flush=True)
    checks = verify(c,ws,ids)
    assert checks == verify(c,ws,ids)
    pub = publish(c,ws)
    print(pub["version_hash"],len(checks),flush=True)
    return pub,ids


def refuse(c, ws, ids):
    for key, case, text, sig in [
        ("early", "chain", "{ let n = a; if flag { return a; } return n; }", None),
        ("tail", "chain", "{ let n = a; if flag { return n; } return a; }", None),
        ("twice", "identity", "{ let n = a; let other = a; return other; }", None),
        ("after", "identity", "{ let n = a; let bad = a.left.base.id; return n; }", None),
        ("wrong", "mixed", "{ if flag { return a; } return b; }", None),
        ("both", "mixed", "{ if flag { return a; } return b; }", "(a: C, b: C, flag: Bool) -> C"),
        ("discard", "carry", "{ return b; }", "(a: C, b: C) -> C"),
        ("extract", "identity", "{ return a.left; }", "(a: C) -> P"),
        ("convert", "identity", "{ return a; }", "(a: C) -> P"),
        ("ambiguous", "selectid", "{ return b.base.id; }", None),
        ("width", "selectid", "{ return b.other.base.id; }", "(a: S, b: S) -> U64"),
        ("shared", "choose", "{ b.right.amount = 1i64; if flag { return a.left.base.id; } return b.right.amount; }", None),
        ("alias", "read", "{ if flag { return family::selectid(&*one, &*two); } family::selectid(&*one, &*one) }", None),
        ("use", "give", CASES["give"][1].replace("&*two, item", "item, item"), None),
        ("borrow", "give", CASES["give"][1].replace("&*two, item", "&*two, &*one"), None),
        ("stale", "passback", "{ family::missing(a) }", None),
    ]:
        apply(c, ws, key, ops(ids, case, text, sig)[:1], succeeds=False)
    stale = ops(ids, "selectid", "{ return a.left.base.id; }")
    stale[2]["expected_implementation"] = ids["selectid"]
    failure = apply(c, ws, "replace", stale, succeeds=False)
    assert "no longer matches selected provider" in failure["message"], failure
    assert c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]


def replay(c, work, pub, ids):
    restored = c.call("import_package",dict(path=str(work/"repo"/"checkout"/"family")))
    assert restored["version_hash"] == pub["version_hash"]
    ws = c.call("open_workspace",dict(package_name="family"))
    verify(c, ws, ids)
    raw = c.call("inspect_spg",dict(package_name="family", mode="raw", include_record_graph=True))
    tables = raw["tables"]
    for key in ORDER[1:]:
        impl = ids[key]
        row = tables["functions"][impl]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert impl == digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"],provided_contract_hash=ids["plain"],**TARGET))
        targets = {(edge["relation"],edge["target"]["key"]) for edge in raw["record_graph"]["edges"]
                   if edge["source"]["key"]==impl}
        assert ("Structure",ids["pair"]) in targets
        if key in ("give","read","passback"):
            provider = ids[dict(give="relay",read="selectid",passback="identity")[key]]
            assert ("Callee",provider) in targets and ("RequiredContract",ids["plain"]) in targets
        ws = apply(c, ws, "again"+key, ops(ids,key,row["canonicalBody"])[:1])
        assert ws["identities"][key] == impl
    refuse(c,ws,ids)
    for level in (0,3):
        built = c.call("build_package",dict(package_name="family",target="linux-x86_64",optimize=bool(level)))
        code = """
fn main() {
    for flag in [true,false] {
        let a = MAKE();
        let mut b = MAKE();
        b.left.base.id = 90;
        b.right.base.id = 91;
        b.other.base.id = 92;
        assert_eq!(CHOOSE(&a,&b,flag), if flag {92} else {30});
        assert_eq!(READ(&a,&b,flag), if flag {91} else {31});
        let out = GIVE(PASSBACK(CHAIN(MAKE(),flag)),&a,&b,flag);
        let own = MIXED(&a,CARRY(&a,out),flag);
        assert_eq!((own.left.base.id,own.right.base.id,own.other.base.id),(30,31,32));
        assert_eq!((own.left.amount,own.right.amount,own.other.amount),(1,-3,9));
        assert_eq!((a.left.base.id,b.left.base.id),(30,90));
    }
}"""
        def linked(program):
            for key in ORDER:
                program = program.replace(key.upper()+"(", "llmlang_native::"+built["exports"]["family."+key]+"(")
            return program
        run_native_witness(work,built,level,"linear",linked(code))
        run_native_witness(work,built,level,"moved",linked("""
fn main() { let a = MAKE(); let _out = CHAIN(a,true); let _bad = a.left.base.id; }
"""),expected_error="use of moved value")
        run_native_witness(work,built,level,"conflict",linked("""
fn main() { let a = MAKE(); let _out = CARRY(&a,a); }
"""),expected_error="cannot move out of")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        work = Path(directory)
        binary = Path(sys.argv[1]).resolve()
        with session(binary,work/"author") as c:
            pub,ids = author(c)
            clean_git_package(work/"repo",pub)

        with session(binary,work/"author-sqlite","sqlite") as c:
            other,pins = author(c)
            assert other["version_hash"] == pub["version_hash"] and pins == ids

        for backend in ("file","sqlite"):
            with session(binary,work/backend,backend) as c:
                replay(c,work,pub,ids)
                print(backend,"verified",flush=True)
