"""Guarded noCopy assembly with outstanding inputs and exact cleanup calls."""
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from unified_partial_parent import drop_paths
from unified_owned_assembly import (
    NAME, TARGET, apply, cleanup, clean_git_package, create, declaration, definitions,
    digest, function, join, make, record, run_native_witness, scope, session, setup,
)

PARTS = ["left", "middle", "tail", "right"]


def guarded(ids, count, name=None):
    p, m, b = (record(ids, k) for k in ("plus", "minus", "bundle"))
    sig = f'(first: {p}, last: {p}, debit: {m}, fail: Bool) -> {{"result":[{b},"I32"]}}'
    sources = ["last", "debit", "Record_"+ids["tail"]+" { amount: 4i64 }", "first"]
    prefix = " ".join(f"let stage{i} = {src};" for i, src in enumerate(sources[:count]))
    fields = ", ".join(k+": "+(f"stage{i}" if i < count else sources[i]) for i, k in enumerate(PARTS))
    body = f'{{ {prefix} if fail {{ return Err(17i32); }} Ok(Record_{ids["bundle"]} {{ {fields}, count: 3i64 }}) }}'
    return function(ids, name or f"guard{count}", sig, body)


def author(c):
    # Plus has an inert base. Minus owns a cleanup-bearing base. Repeated
    # Plus arguments must still be accounted for when they have no calls.
    ops = definitions()
    start = next(i for i,op in enumerate(ops) if op.get("id")=="plusrules")
    end = next(i for i,op in enumerate(ops) if op.get("id")=="minusrules")
    ops[start:end] = [*declaration(NAME, "quiet", "amount"),
                      *declaration(NAME, "plus", "delta", [("base", "quiet")])]
    start = next(i for i,op in enumerate(ops) if op.get("id")=="bundlerules")
    ops[start:] = declaration(NAME, "bundle", "count", list(zip(PARTS, ["plus","minus","tail","plus"])))
    ws = apply(c, create(c,NAME), "types", ops)
    ids = ws["identities"].copy()
    ws = apply(c, ws, "release", cleanup(NAME,"base",ids,4)+cleanup(NAME,"tail",ids,9))
    ids.update(ws["identities"])
    plain = dict(ids, base=ids["quiet"])
    for ops in [make(plain,"one","plus",10,1), make(plain,"two","plus",20,2),
                make(ids,"three","minus",30,-3), *[guarded(ids,i) for i in range(4)]]:
        ws = apply(c, ws, ops[0]["id"], ops)
        ids.update(ws["identities"])
    before = verify(c, ws, ids)
    old = ids["baserelease"]
    changed = cleanup(NAME,"base",ids,8)
    changed[2]["expected_implementation"] = old
    ws = apply(c, ws, "repin", changed)
    ids.update(ws["identities"])
    assert old != ids["baserelease"]
    after = verify(c, ws, ids)
    assert before.keys() == after.keys() and all(before[k] != after[k] for k in before)
    return ids, after, c.call("commit_workspace", scope(ws))


def verify(c, ws, ids):
    r = c.call("verify_workspace",scope(ws))["report"]
    assert r["ok"], str(r)[:600]
    checks = r["report"]["state_construction_checks"]
    assert len(checks) == 38
    pins = {}
    for count in range(4):
        impl = ids[f"guard{count}"]
        rows = [x for x in checks if x["implementation_hash"] == impl]
        assert len(rows) == 8
        for x in rows:
            assert x["status"] == "VERIFIED" and x["root_layout_hash"] == ids["bundlelayout"]
            pins[impl,tuple(x["component_path"])] = x["projected_input_digest"]
            moves = x["owned_moves"]
            assert moves == [dict(parameter_index=i,component_path=[alias],struct_impl_hash=ids[k],
                            layout_hash=ids[k+"layout"],type_hash=ids[k+"type"])
                            for i,alias,k in [(1,"left","plus"),(2,"middle","minus"),(0,"right","plus")]]
            base,tail = x["cleanup_sequence"]
            assert [base["component_path"],tail["component_path"]] == [["middle","base"],["tail"]]
            assert [base["callee_impl_hash"],tail["callee_impl_hash"]] == [ids["baserelease"],ids["tailrelease"]]
            assert base["required_contract_hash"] == tail["required_contract_hash"] == ids["plain"]
            err = x["partial_initialization"]
            assert err["initialized"] == PARTS[:count] and err["error"] == 17
            inv = err["ownership"]
            assert inv["root_initialized"] is False
            assert inv["staged_moves"] == moves[:min(count,2)]
            pending = [{k:v for k,v in m.items() if k!="component_path"} for m in moves[min(count,2):]]
            assert inv["remaining_parameters"] == sorted(pending,key=lambda p:p["parameter_index"])
            param = dict(base,parameter_index=2,component_path=["base"])
            assert inv["parameter_cleanups"] == ([param] if count<2 else [])
            assert err["cleanup_sequence"] == [[param],[param],[base],[tail,base]][count]
    return pins


def negatives(c, ws, ids):
    for label,old,new in [
        ("double","right: first","right: last"), ("leak","middle: debit","middle: stage0"),
        ("borrow","right: first","right: &first"), ("root","count: 3i64","count: fail"),
        ("wrong","middle: debit","middle: first"), ("stale",ids["bundle"],ids["bundlelayout"]),
        ("cleanup","return Err","drop(debit); return Err"),
    ]:
        op = guarded(ids,1,"bad")[0]
        assert old in op["canonical_body"]
        op["canonical_body"] = op["canonical_body"].replace(old,new)
        apply(c,ws,label,[op],succeeds=False)
    stale = cleanup(NAME,"base",ids,5)
    stale[2]["expected_implementation"] = ids["tailrelease"]
    apply(c,ws,"staleprovider",stale,succeeds=False)
    bad_drop = cleanup(NAME,"base",ids,-1)
    bad_drop[2]["expected_implementation"] = ids["baserelease"]
    work = apply(c,c.call("open_workspace",dict(package_name=NAME)),"wrongcleanup",bad_drop)
    r = c.call("verify_workspace",scope(work))["report"]
    assert not r["ok"] and any(x["implementation_hash"]==work["identities"]["baserelease"]
                               and x["status"]=="REJECTED" for x in r["report"]["state_mutation_checks"])
    assert c.call("commit_workspace",scope(work),succeeds=False)["code"]=="VerificationFailed"
    for count in [1,3]:
        ops = guarded(ids,count,"bad")
        ops[0]["canonical_body"] = ops[0]["canonical_body"].replace("amount: 4i64","amount: -4i64")
        bad = apply(c,c.call("open_workspace",dict(package_name=NAME)),"invalid",ops)
        report = c.call("verify_workspace",scope(bad))["report"]
        assert not report["ok"]
        assert any(x["implementation_hash"]==bad["identities"]["bad"] and x["component_path"]==["tail"]
                   and x["status"]=="REJECTED" for x in report["report"]["state_construction_checks"])
        assert c.call("commit_workspace",scope(bad),succeeds=False)["code"]=="VerificationFailed"


def replay(c, root, path, pub, ids, pins):
    assert c.call("import_package",dict(path=str(path)))["version_hash"] == pub["version_hash"]
    ws = c.call("open_workspace",dict(package_name=NAME))
    assert verify(c,ws,ids) == pins == verify(c,ws,ids)
    raw = c.call("inspect_spg",dict(package_name=NAME,mode="raw",include_record_graph=True))
    for count in range(4):
        key = f"guard{count}"
        row = raw["tables"]["functions"][ids[key]]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert ids[key] == digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"],provided_contract_hash=ids["plain"],**TARGET))
        assert "debit" in row["canonicalBody"] and ("stage0" in row["canonicalBody"]) == bool(count)
        op = dict(guarded(ids,count)[0],canonical_body=row["canonicalBody"])
        ws = apply(c,ws,"again"+key,[op])
        assert ws["identities"][key] == ids[key]
    negatives(c,ws,ids)
    for level in (0,3):
        built = c.call("build_package",dict(package_name=NAME,target="linux-x86_64",optimize=bool(level)))
        assert built["verification_status"]=="unchecked"
        def export(key):
            return "llmlang_native::"+built["exports"][NAME+"."+key]
        args = ",".join(export(k)+"()" for k in ("one","two","three"))
        body = "fn main(){"
        for count in range(4):
            symbol = export(f"guard{count}")
            body += f"""
            assert!(matches!({symbol}({args},true), Err(17)));
            let p={symbol}({args},false).unwrap();
            assert_eq!((p.left.base.amount,p.middle.base.amount,p.right.base.amount,p.tail.amount),(20,30,10,4));
            drop(p);"""
        run_native_witness(root,built,level,"guard",body+"}")
        if not level:
            assembly = subprocess.check_output(["objdump","-drC",built["artifact"]],text=True)
            for count in range(4):
                paths = drop_paths(assembly,built["exports"][NAME+f".guard{count}"])
                expected = ([ids["tail"]] if count == 3 else []) + [ids["minus"]]
                assert paths == [[],expected], (count,paths,expected)


def conflict(c):
    ws,ids = setup(c)
    for count in (0,2):
        op = join(ids,"bad",True)[0]
        for alias,local,arg in [("left","a","last"),("right","b","first"),("middle","c","debit")][count:]:
            op["canonical_body"] = op["canonical_body"].replace(f"let {local} = {arg};","").replace(f"{alias}: {local}",f"{alias}: {arg}")
        error = apply(c,ws,"ambiguous"+str(count),[op],succeeds=False)
        assert "unspecified relative cleanup order" in str(error),error


def run(binary,root,store):
    with session(binary,root/"conflict",store) as c:
        conflict(c)
    with session(binary,root/"author",store) as c:
        ids,pins,pub = author(c)
        print(store,pub["version_hash"],ids["guard1"],ids["baserelease"],flush=True)
        path = clean_git_package(root/"git",dict(package_name=NAME,package_path=pub["package_path"]))
    with session(binary,root/"cold",store) as c:
        replay(c,root,path,pub,ids,pins)
    print(store,"passed",flush=True)


if __name__=="__main__":
    with TemporaryDirectory() as root:
        for store in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(),Path(root)/store,store)
