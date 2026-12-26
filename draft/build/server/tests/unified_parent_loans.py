"""Repeated components across distinct loan roots, through ordinary MCP."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys

from unified_multiple_parents import (
    PATHS, TARGET, apply, clean_git_package, create, definitions, digest,
    public_function, publish, run_native_witness, scope, session,
)
from unified_parent_linear import MAKE


CASES = {
    "make": ("() -> C", MAKE),
    "exchange": ("(a: X, b: X) -> I64", """{
        let saved = a.left.base.id;
        a.left.base.id = b.other.base.id;
        b.other.base.id = saved;
        b.right.amount = a.right.amount;
        return saved;
    }"""),
    "route": ("(a: X, b: X, flag: Bool) -> I64", """{
        if flag { return family::exchange(&mut *a, &mut *b); }
        family::exchange(&mut *b, &mut *a)
    }"""),
    "patch": ("(a: S, b: X, flag: Bool) -> I64", """{
        let saved = b.left.amount;
        b.left.amount = 9i64;
        b.left.amount = a.left.amount;
        if flag { return saved; }
        b.other.amount = a.other.amount;
        return b.left.amount;
    }"""),
    "transfer": ("(a: C, b: X, flag: Bool) -> C", """{
        a.right.base.id = b.other.base.id;
        b.left.base.id = a.other.base.id;
        if flag { return a; }
        b.right.amount = a.right.amount;
        return a;
    }"""),
}


def ops(ids, key, body=None, signature=None):
    proto, text = CASES[key]
    ty = '{"struct_impl_hash":"' + ids["pair"] + '"}'
    proto = (signature or proto).replace("C", ty)
    for letter, mode in [("S", "shared"), ("X", "exclusive")]:
        proto = proto.replace(letter, '{"borrow":"' + mode + '","type":' + ty + '}')
    text = body or text
    for letter, name in [("C","pair"), ("P","positive"), ("N","negative"), ("B","base")]:
        text = text.replace("Record_" + letter, "Record_" + ids[name])
    rows = public_function("family", key, proto, text)
    rows[0]["provided_contract"] = rows[1]["public_contract"] = ids["plain"]
    rows[0].update(TARGET)
    rows[2].update(TARGET)
    return rows


def verify(c, ws, ids):
    report = c.call("verify_workspace", scope(ws))["report"]
    assert report["ok"], str(report)[:1000]
    checks = report["report"]["state_mutation_checks"]
    for key in list(CASES)[1:]:
        for flag in ([True, False] if key == "route" else [None]):
            arm = [r for r in checks if r["implementation_hash"] == ids[key] and r.get("guard_value") == flag]
            assert arm and all(r["status"] == "VERIFIED" for r in arm)
            inputs = [(i, p, "whole_input", None) for i in range(2) for p in PATHS]
            if key in ("exchange", "route"):
                a, b = (1, 0) if flag is False else (0, 1)
                expected = [(b,"right","write",4), (a,"left.base","operation_exit",None),
                            (b,"other.base","operation_exit",None)]
                if key == "route":
                    assert all(r["argument_slots"] == [a,b] and r["callee_impl_hash"] == ids["exchange"] for r in arm)
            elif key == "patch":
                expected = [(1, p, "operation_exit", step) for step in (4,None) for p in ("","left")]
                expected.append((1,"other","operation_exit",None))
            else:
                expected = [(i,p,"operation_exit",step) for i,p in [(0,"right.base"), (1,"left.base")] for step in (3,None)]
                expected.append((1,"right","write",4))
            for r in arm:
                path = ".".join(r["component_path"])
                assert r["layout_hash"] == ids[PATHS[path]+"layout"]
                assert r["contract_hash"] == ids[PATHS[path]+"rules"]
                assert r["root_struct_impl_hash"] == ids["pair"]
                assert r["loan_update"]["transfer"] == (0 if key == "transfer" else None)
                item = (r["parameter_index"],path,r["check_boundary"],r.get("step"))
                remaining = inputs if item[2] == "whole_input" else expected
                assert item in remaining, (key,item,remaining)
                remaining.remove(item)
            assert not inputs and not expected, (key,inputs,expected)
    return checks


def author(c):
    ws = apply(c, create(c, "family"), "defs", definitions("family", True))
    ids = ws["identities"].copy()
    for key in CASES:
        ws = apply(c, ws, key, ops(ids,key))
        ids[key] = ws["identities"][key]
        print(key, ids[key], flush=True)
    rows = verify(c, ws, ids)
    assert rows == verify(c, ws, ids)
    pub = publish(c,ws)
    print(pub["version_hash"], len(rows), flush=True)
    return pub,ids


def refuse(c, ws, ids):
    patch = CASES["patch"][1]
    route = CASES["route"][1]
    transfer = CASES["transfer"][1]
    for name, key, source, proto in [
        ("shared","patch",patch.replace("b.other.amount =", "a.other.amount ="),None),
        ("unknown","patch",patch.replace("a.left.amount","a.base.amount"),None),
        ("alias","route",route.replace("&mut *b, &mut *a", "&mut *b, &mut *b"),None),
        ("missing","route",route.replace("exchange","missing"),None),
        ("origin","transfer",transfer.replace("return a;", "return b;",1),None),
        ("duplicate","transfer",transfer.replace("b.left.base.id", "let stolen = a; b.left.base.id"),None),
        ("owners","transfer",transfer,"(a: C, b: C, flag: Bool) -> C"),
    ]:
        apply(c,ws,name,ops(ids,key,source,proto)[:1],succeeds=False)
    stale = ops(ids, "exchange", CASES["exchange"][1].replace("b.other.base.id", "b.right.base.id"))
    stale[2]["expected_implementation"] = ids["exchange"]
    err = apply(c,ws,"stale",stale,succeeds=False)
    assert "no longer matches selected provider" in err["message"], err
    assert c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]

    for name, source, path, step, boundary in [
        ("immediate", patch.replace("b.left.amount = 9i64;", "b.right.amount = 2i64; b.right.amount = -1i64;"),
         "right",2,"write"),
        ("prefix", patch.replace("b.left.amount = a.left.amount;", "").replace("b.other.amount =", "b.left.amount = 1i64; b.other.amount ="),
         "",3,"operation_exit"),
        ("final", patch.replace("b.other.amount = a.other.amount;", "b.other.amount = -1i64;"),
         "other",None,"operation_exit"),
        ("sibling", patch.replace("b.left.amount = a.left.amount;", "b.left.amount = a.other.amount;"),
         "",4,"operation_exit"),
    ]:
        current = c.call("open_workspace",dict(package_name="family"))
        change = ops(ids,"patch",source)
        change[2]["expected_implementation"] = ids["patch"]
        bad = apply(c,current,name,change)
        impl = bad["identities"]["patch"]
        assert impl != ids["patch"]
        report = c.call("verify_workspace",scope(bad))["report"]
        assert not report["ok"], name
        failed = [r for r in report["report"]["state_mutation_checks"]
                  if r["implementation_hash"] == impl and r["status"] == "REJECTED"]
        assert any(r["parameter_index"] == 1 and ".".join(r["component_path"]) == path
                   and r["check_boundary"] == boundary and r.get("step") == step for r in failed), (name,str(failed)[:700])
        assert c.call("commit_workspace",scope(bad),succeeds=False)["code"] == "VerificationFailed"
        print(name, "rejected", flush=True)


def replay(c, work, pub, ids):
    restored = c.call("import_package",dict(path=str(work/"repo"/"checkout"/"family")))
    assert restored["version_hash"] == pub["version_hash"]
    ws = c.call("open_workspace",dict(package_name="family"))
    verify(c, ws, ids)
    raw = c.call("inspect_spg",dict(package_name="family", mode="raw", include_record_graph=True))
    for key in list(CASES)[1:]:
        impl = ids[key]
        row = raw["tables"]["functions"][impl]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert impl == digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"],provided_contract_hash=ids["plain"],**TARGET))
        targets = {(edge["relation"],edge["target"]["key"]) for edge in raw["record_graph"]["edges"]
                   if edge["source"]["key"]==impl}
        assert ("Structure",ids["pair"]) in targets
        if key == "route":
            assert ("Callee",ids["exchange"]) in targets and ("RequiredContract",ids["plain"]) in targets
        ws = apply(c,ws,"again"+key,ops(ids,key,row["canonicalBody"])[:1])
        assert ws["identities"][key] == impl
    refuse(c,ws,ids)
    for level in (0,3):
        built = c.call("build_package",dict(package_name="family",target="linux-x86_64",optimize=bool(level)))
        def linked(program):
            for key in CASES:
                program = program.replace(key.upper()+"(", "llmlang_native::"+built["exports"]["family."+key]+"(")
            return program
        run_native_witness(work,built,level,"loans",linked("""
fn main() {
    for flag in [true,false] {
        let mut a = MAKE();
        let mut b = MAKE();
        b.left.base.id = 90;
        b.other.base.id = 92;
        b.right.amount = -7;
        let saved = ROUTE(&mut a,&mut b,flag);
        assert_eq!(saved, if flag {30} else {90});
        assert_eq!((a.left.base.id, a.other.base.id, b.left.base.id, b.other.base.id),
                   if flag {(92,32,90,30)} else {(30,90,32,92)});
        assert_eq!((a.right.amount,b.right.amount), if flag {(-3,-3)} else {(-7,-7)});
        b.left.amount = 4;
        b.other.amount = 12;
        assert_eq!(PATCH(&a,&mut b,flag), if flag {4} else {1});
        assert_eq!((b.left.amount,b.other.amount), (1,if flag {12} else {9}));
        b.right.amount = -12;
        let item = TRANSFER(a,&mut b,flag);
        assert_eq!(b.left.base.id, item.other.base.id);
        assert_eq!(b.right.amount,if flag {-12} else {-7});
        assert_eq!((item.right.base.id,b.right.base.id),(if flag {30} else {92},31));
    }
}"""))
        run_native_witness(work,built,level,"alias",linked("""
fn main() { let mut a = MAKE(); let _ = EXCHANGE(&mut a,&mut a); }
"""),expected_error="cannot borrow")
        run_native_witness(work,built,level,"moved",linked("""
fn main() { let a = MAKE(); let mut b = MAKE(); let _out = TRANSFER(a,&mut b,true); let _bad = a.left.base.id; }
"""),expected_error="use of moved value")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        work = Path(directory)
        binary = Path(sys.argv[1]).resolve()
        for store in ("file","sqlite"):
            with session(binary,work/("author"+store),store) as c:
                package,pins = author(c)
                if store == "file":
                    pub,ids = package,pins
                    clean_git_package(work/"repo",pub)
                else:
                    assert package["version_hash"] == pub["version_hash"] and pins == ids
            with session(binary,work/store,store) as c:
                replay(c,work,pub,ids)
                print(store,"verified",flush=True)
