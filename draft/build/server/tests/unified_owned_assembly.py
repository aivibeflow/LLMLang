"""Move complete noCopy inputs into distinct physical parent occurrences."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import subprocess
from unified_parent_cleanup import cleanup, check_drop_order
from unified_parent_record import declaration, invariant
from unified_multiple_parents import (
    TARGET, apply, clean_git_package, create, digest, public_function, run_native_witness, scope, session,
)

NAME = "assembly"
PARENTS = [("left","plus"),("right","plus"),("middle","minus"),("tail","tail")]
PATHS = {"":"bundle", "left":"plus", "middle":"minus", "right":"plus", "tail":"tail",
         "left.base":"base","middle.base":"base","right.base":"base"}


def definitions(strict=False):
    base = declaration(NAME,"base","amount")
    base[1]["cleanup"] = "release"
    base[0]["rules"][0]["check_boundary"] = "write"
    plus = declaration(NAME,"plus","delta",[("base","base")])
    minus = declaration(NAME,"minus","delta",[("base","base")])
    minus[0] = invariant("minusrules",["delta"],"le")
    tail = declaration(NAME,"tail","amount")
    tail[1]["cleanup"] = "release"
    bundle = declaration(NAME,"bundle","count",PARENTS)
    bundle[0] = invariant("bundlerules",["left","base","amount"],"gt" if strict else "ge")
    return [dict(op="put_contract",id="plain",rules=[]),*base,*plus,*minus,*tail,*bundle]


def setup(c, strict=False):
    ws = apply(c,create(c,NAME),"defs",definitions(strict))
    ids = ws["identities"].copy()
    ws = apply(c,ws,"cleanup",cleanup(NAME,"base",ids,4)+cleanup(NAME,"tail",ids,9))
    ids.update(ws["identities"])
    return ws,ids


def function(ids, name, sig, body):
    ops = public_function(NAME,name,sig,body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def record(ids,key):
    return '{"struct_impl_hash":"'+ids[key]+'"}'


def make(ids,name,part,amount,delta):
    body = "{ Record_"+ids[part]+" { base: Record_"+ids["base"]+" { amount: "+str(amount)+"i64 }, delta: "+str(delta)+"i64 } }"
    return function(ids,name,"() -> "+record(ids,part),body)


def join(ids,name="join",fallible=False):
    p,m,b = (record(ids,k) for k in ("plus","minus","bundle"))
    sig = f"(first: {p}, last: {p}, debit: {m}"
    init = "Record_"+ids["bundle"]+" { left: last, right: first, middle: debit, tail: Record_"+ids["tail"]+" { amount: 4i64 }, count: 3i64 }"
    if fallible:
        sig += ', fail: Bool) -> {"result":['+b+',"I32"]}'
        init = init.replace("left: last","left: a").replace("right: first","right: b").replace("middle: debit","middle: c")
        body = "{ let a = last; let b = first; let c = debit; if fail { return Err(17i32); } Ok("+init+") }"
    else:
        sig += ") -> "+b
        body = "{ "+init+" }"
    return function(ids,name,sig,body)


def author(c):
    ws,ids = setup(c)
    for ops in (make(ids,"one","plus",10,1),make(ids,"two","plus",20,2),make(ids,"three","minus",30,-3),
                join(ids),join(ids,"attempt",True)):
        key = ops[0]["id"]
        ws = apply(c,ws,key,ops)
        ids.update(ws["identities"])
        print(key,ids[key],flush=True)
    verify(c,ws,ids)
    return ids,c.call("commit_workspace",scope(ws))


def verify(c,ws,ids):
    r = c.call("verify_workspace",scope(ws))["report"]
    assert r["ok"],str(r)[:550]
    checks = r["report"]["state_construction_checks"]
    assert len(checks) == 22
    for name in ("join","attempt"):
        rows = [x for x in checks if x["implementation_hash"]==ids[name]]
        assert sorted(".".join(x["component_path"]) for x in rows)==sorted(PATHS)
        for x in rows:
            key = PATHS[".".join(x["component_path"])]
            assert x["status"]=="VERIFIED" and x["projected_input_digest"]
            assert (x["struct_impl_hash"],x["layout_hash"],x["type_hash"],x["contract_hash"]) == tuple(
                ids[key+s] for s in ("","layout","type","rules"))
            assert x["root_layout_hash"]==ids["bundlelayout"]
            assert x["owned_moves"]==[dict(parameter_index=i,component_path=[alias],struct_impl_hash=ids[k],
                layout_hash=ids[k+"layout"],type_hash=ids[k+"type"]) for (alias,k),i in zip(PARENTS,[1,0,2])]
            seq = x["cleanup_sequence"]
            assert [d["component_path"] for d in seq]==[["left","base"],["right","base"],["middle","base"],["tail"]]
            assert [d["callee_impl_hash"] for d in seq]==[ids["baserelease"]]*3+[ids["tailrelease"]]
            assert all(d["required_contract_hash"]==ids["plain"] for d in seq)
            if name=="attempt":
                assert x["partial_initialization"]==dict(initialized=["left","right","middle"],error=17,
                                                          cleanup_sequence=list(reversed(seq[:3])))
    assert {r["implementation_hash"] for r in r["report"]["state_mutation_checks"] if r["status"]=="VERIFIED"} == {
        ids["baserelease"],ids["tailrelease"]}
    return checks


def replay(c,root,path,pub,ids):
    assert c.call("import_package",dict(path=str(path)))["version_hash"]==pub["version_hash"]
    ws=c.call("open_workspace",dict(package_name=NAME))
    assert verify(c,ws,ids)==verify(c,ws,ids)
    raw=c.call("inspect_spg",dict(package_name=NAME,mode="raw",include_record_graph=True))
    tables=raw["tables"]
    for key in ("join","attempt"):
        impl=ids[key]
        row=tables["functions"][impl]
        assert row["bodyHash"]==digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert impl==digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"],provided_contract_hash=ids["plain"],**TARGET))
        assert "last" in row["canonicalBody"] and "debit" in row["canonicalBody"]
        edges={(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"] if e["source"]["key"]==impl}
        assert ("ProvidedContract",ids["plain"]) in edges
        assert ("Signature",row["functionSignatureHash"]) in edges
        assert ("Structure",ids["bundle"]) in edges
        assert len({o["verificationContextHash"] for o in tables["verification_obligations"].values()
                    if o.get("callerImplHash")==impl and o["kind"]=="structure_contract_check"})==8
        op=join(ids,key,key=="attempt")[0]
        ws=apply(c,ws,"again"+key,[dict(op,canonical_body=row["canonicalBody"])])
        assert ws["identities"][key]==impl
    for level in (0,3):
        built=c.call("build_package",dict(package_name=NAME,target="linux-x86_64",optimize=bool(level)))
        assert built["verification_status"]=="unchecked"
        native(root,built,level,ids)
    refuse(c,ws,ids)
    pending_debit(c,ids)


def pending_debit(c,ids):
    # The two staged owners drop before the still-live input. Its release
    # belongs to parameter 2, not to the uninitialized middle component.
    ws = c.call("open_workspace",dict(package_name=NAME))
    ops = join(ids,"pending",True)
    body = ops[0]["canonical_body"].replace("let c = debit;","").replace("middle: c","middle: debit")
    ops[0]["canonical_body"] = body.replace("return Err", "drop(debit); return Err")
    apply(c,ws,"premature",[ops[0]],succeeds=False)
    ops[0]["canonical_body"] = body
    ws = apply(c,ws,"pending",ops)
    report = c.call("verify_workspace",scope(ws))["report"]
    assert report["ok"], str(report)[:550]
    root, = [x for x in report["report"]["state_construction_checks"]
             if x["implementation_hash"] == ws["identities"]["pending"] and not x["component_path"]]
    left, right, middle, _ = root["cleanup_sequence"]
    assert middle["component_path"] == ["middle","base"] and middle["callee_impl_hash"] == ids["baserelease"]
    debit = dict(middle,parameter_index=2,component_path=["base"])
    failure = root["partial_initialization"]
    assert failure["initialized"] == ["left","right"] and failure["error"] == 17
    assert failure["ownership"]["parameter_cleanups"] == [debit]
    assert failure["cleanup_sequence"] == [right,left,debit]


def native(root,built,level,ids):
    from unified_partial_parent import drop_paths
    def link(src):
        for k in ("join","attempt","one","two","three"):
            src=src.replace(k.upper()+"(", "llmlang_native::"+built["exports"][NAME+"."+k]+"(")
        return src
    run_native_witness(root,built,level,"move",link("""
fn main(){
    for p in [JOIN(ONE(),TWO(),THREE()),ATTEMPT(ONE(),TWO(),THREE(),false).unwrap()] {
        assert_eq!((p.left.base.amount,p.right.base.amount,p.middle.base.amount),(20,10,30));
        assert_eq!((p.left.delta,p.right.delta,p.middle.delta,p.tail.amount,p.count),(2,1,-3,4,3));
        fn check<T>(_: &T){ assert!(std::mem::needs_drop::<T>()); } check(&p);
        drop(p);
    }
    assert!(matches!(ATTEMPT(ONE(),TWO(),THREE(),true),Err(17)));
}"""))
    run_native_witness(root,built,level,"duplicate",link("""
fn main(){let a=ONE();let _out=JOIN(a,a,THREE());}
"""),expected_error="use of moved value")
    if not level:
        # Keep result/array drop glue out of this independent IR trace.
        (root/"complete_0.rs").write_text(link("fn main(){drop(JOIN(ONE(),TWO(),THREE()));}"))
        check_drop_order(root,built,ids,witness="complete",owner_pin="bundle",members=[k for _,k in PARENTS])
        assembly=subprocess.check_output(["objdump","-drC",built["artifact"]],text=True)
        assert drop_paths(assembly,built["exports"][NAME+".attempt"]) == [[],[ids["minus"],ids["plus"],ids["plus"]]]


def refuse(c,ws,ids):
    for label,guard,old,new in [
        ("reuse",False,"right: first","right: last"),
        ("borrow",False,"left: last","left: &last"),
        ("extract",False,"left: last","left: last.base"),
        ("wrong",False,"left: last, right: first, middle: debit","left: debit, right: first, middle: last"),
        ("order",False,"left: last, right: first","right: first, left: last"),
        ("ambiguous",False,"right: first","left: first"),
        ("stale",False,ids["bundle"],ids["bundlelayout"]),
        ("repeat",True,"let b = first","let b = last"),
        ("shadow",True,"let a = last","let first = last"),
        ("moved",True,"right: b","right: first"),
        ("omitted",True,"let c = debit;",""),
        ("late",True,"let c = debit; if fail { return Err(17i32); }","if fail { return Err(17i32); } let c = debit;"),
    ]:
        op=join(ids,"bad",guard)[0]
        assert old in op["canonical_body"]
        op["canonical_body"]=op["canonical_body"].replace(old,new)
        assert apply(c,ws,label,[op],succeeds=False)["code"] in ("InvalidArgument","ValidationFailed")
    op=join(ids,"bad")[0]
    p=record(ids,"plus")
    op["signature"]=op["signature"].replace("first: "+p,'first: {"borrow":"shared","type":'+p+"}")
    apply(c,ws,"alias",[op],succeeds=False)
    stale=cleanup(NAME,"base",ids,8)
    stale[2]["expected_implementation"]=ids["tailrelease"]
    apply(c,ws,"stale_drop",stale,succeeds=False)
    assert c.call("inspect_workspace",dict(workspace_id=ws["workspace_id"]))["revision"]==ws["revision"]
    for label,ops,k in [("cleanup",cleanup(NAME,"base",ids,-1),"baserelease"),("suffix",join(ids,"bad"),"bad")]:
        if label=="cleanup":
            ops[2]["expected_implementation"]=ids[k]
        else:
            ops[0]["canonical_body"]=ops[0]["canonical_body"].replace("amount: 4i64","amount: -4i64")
        fresh=c.call("open_workspace",dict(package_name=NAME))
        bad=apply(c,fresh,label,ops)
        r=c.call("verify_workspace",scope(bad))["report"]
        assert not r["ok"]
        section="state_mutation_checks" if label=="cleanup" else "state_construction_checks"
        assert any(x["status"]=="REJECTED" and x["implementation_hash"]==bad["identities"][k]
                   for x in r["report"][section])
        assert c.call("commit_workspace",scope(bad),succeeds=False)["code"]=="VerificationFailed"


def strict(c):
    ws,ids=setup(c,True)
    # A positive literal satisfies the left-only rule. Its same-type
    # sibling has only the weaker nonnegative entry guarantee.
    literal="Record_"+ids["plus"]+" { base: Record_"+ids["base"]+" { amount: 5i64 }, delta: 0i64 }"
    for name,left,right in [("good",literal,"first"),("wrong","first",literal)]:
        ops=join(ids,name)
        for op in ops[:2]:
            op["signature"]=op["signature"].replace("last: "+record(ids,"plus")+", ","")
        ops[0]["canonical_body"]=ops[0]["canonical_body"].replace("left: last, right: first","left: "+left+", right: "+right)
        ws=apply(c,ws,name,ops)
        r=c.call("verify_workspace",scope(ws))["report"]
        assert r["ok"]==(name=="good")
    bad,=[x for x in r["report"]["state_construction_checks"] if x["status"]=="REJECTED"]
    assert bad["implementation_hash"]==ws["identities"]["wrong"] and bad["component_path"]==[]
    assert bad["arguments"]["owned.p0.base.amount"] == 0
    print("counterexample",bad["arguments"],flush=True)
    assert c.call("commit_workspace",scope(ws),succeeds=False)["code"]=="VerificationFailed"


def run(binary,root,store):
    with session(binary,root/"author",store) as c:
        ids,pub=author(c)
        print(store,pub["version_hash"],ids["bundlelayout"],flush=True)
        path=clean_git_package(root/"git",dict(package_name=NAME,package_path=pub["package_path"]))
    with session(binary,root/"cold",store) as c:
        replay(c,root,path,pub,ids)
    with session(binary,root/"strict",store) as c:
        strict(c)
    print(store,"passed",flush=True)


if __name__=="__main__":
    with TemporaryDirectory() as root:
        for store in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(),Path(root)/store,store)
