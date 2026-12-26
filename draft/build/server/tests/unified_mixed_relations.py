"""Mixed whole record owner and immutable parameter mappings over HTTP MCP."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unified_inherited_relations import (
    BODY, CLAIM, TARGET, apply, clean_git_package, create, declarations, digest,
    local, public_function, publish, run_native_witness, scope, session,
)

TRANSFER = "record_result(left.x = origin.left.x, right.x = origin.right.x)"
MOVE = "{ let saved = origin; let live = saved; return live; }"


def defs(owner, linear, promise=None):
    ops = declarations(owner, promise or (TRANSFER if linear else CLAIM))
    if linear:
        ops = ops[:next(i for i,op in enumerate(ops) if op.get("id")=="finishrules")]
        next(op for op in ops if op.get("id")=="start")["copy_policy"]="forbidden"
    return ops


def function(ids, owner, name, body, relay=False):
    record = '{"struct_impl_hash":"'+ids["start"]+'"}'
    shared = '{"borrow":"shared","type":'+record+'}'
    result = '{"struct_impl_hash":"'+ids.get("finish",ids["start"])+'"}'
    roles = dict(peer=shared,origin=record,audit=shared)
    order = ("audit","peer","origin") if relay else ("peer","origin","audit")
    sig = "("+", ".join(k+": "+roles[k] for k in order)+") -> "+result
    body = body.replace("OUT",ids.get("finish","")).replace("CELL",ids["cell"])
    ops = public_function(owner,name,sig,body)
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["mapping"]
    return ops


def call(owner):
    return "{ return "+owner+"::step(&*peer, origin, &*audit); }"


def verify(c,ws,ids,key):
    r=c.call("verify_workspace",scope(ws))["report"]
    assert r["ok"], str(r)[:1100]
    report=r["report"]
    linear="finish" not in ids
    checks=report["record_result_checks"]
    for x in checks:
        assert x["status"]=="VERIFIED" and x["contract_hash"]==ids["mapping"]
        paths=x["typed_paths"]
        assert paths["inputs"]=={f"{n}.{p}.x":"I32" for n in ("origin","peer","audit") for p in ("left","right")}
        for role,root in [("input","start"),("result","start" if linear else "finish")]:
            rules=paths["premises"][role]
            assert len(rules)==(9 if role=="input" else 3)
            for rule in rules:
                part="cell" if rule["component_path"] else root
                assert (rule["struct_impl_hash"],rule["layout_hash"],rule["type_hash"],rule["contract_hash"])==tuple(
                    ids[part+s] for s in ("","layout","type","rules"))
        if x["implementation_hash"]==ids[key]:
            ref=x["public_result_call"]
            assert ref["argument_slots"]==[1,2,0] and ref["callee_impl_hash"]==ids["step"]
            assert ref["required_contract_hash"]==ids["mapping"]
            assert any(y["kind"]=="call_refinement" and y["implementation_hash"]==ids["step"]
                       and y["typed_paths"]["selected_call"]==paths["selected_call"] for y in checks)
        elif linear:
            flow=x["immutable_exits"]
            moves=[] if ids.get("direct") else [[1,3],[3,4]]
            assert flow["owner"]==1 and flow["moves"]==moves
            assert flow["origins"]==[dict(exit="normal",transfer=4 if moves else 1)]
    assert {x["kind"] for x in checks if x["implementation_hash"]==ids[key]}=={"body_conformance","public_refinement"}
    rows=report["state_mutation_checks"]
    for impl,output in [(ids[key],3)]+([(ids["step"],1)] if linear else []):
        actual=[(x["check_boundary"],x["parameter_index"],x["component_path"]) for x in rows if x["implementation_hash"]==impl]
        expect=[("whole_input",i,p) for i in range(3) for p in ([],["left"],["right"])]
        expect+=[("whole_result",output,p) for p in ([],["left"],["right"])]
        assert sorted(actual)==sorted(expect),actual
    if not linear:
        assert sorted((x["component_path"],x["check_boundary"]) for x in report["state_construction_checks"])==[
            ([],"operation_exit"),(["left"],"write"),(["right"],"write")]
    return checks


def author(c,linear,body=None):
    owner="linear" if linear else "mixed"
    ws=apply(c,create(c,owner),"defs",defs(owner,linear))
    ids=ws["identities"].copy()
    ws=apply(c,ws,"step",function(ids,owner,"step",body or (MOVE if linear else BODY)))
    ids.update(ws["identities"])
    ws=apply(c,ws,"relay",function(ids,owner,"relay",call(owner),True))
    ids.update(ws["identities"])
    ids["direct"]=body=="{ return origin; }"
    checks=verify(c,ws,ids,"relay")
    pub=publish(c,ws)
    print(owner,pub["version_hash"],ids["step"],ids["relay"],flush=True)
    return ids,pub,checks


def imported(c,ids,pub):
    owner=pub["package_name"]
    client=owner+"client"
    requirement=dict(function(ids,owner,"step",MOVE if owner=="linear" else BODY)[1],public_contract=local("mapping"))
    pin=dict(op="put_import",type="native_package",library=owner,version=pub["version_hash"])
    retained=[op for op in defs(owner,owner=="linear") if op["op"]!="bind_structure"]
    base=create(c,client)
    apply(c,base,"stale",retained+[dict(pin,version="e"*64),requirement],succeeds=False)
    apply(c,base,"nolayout",[o for o in retained if o.get("id")!="starttype"]+[pin,requirement],succeeds=False)
    ws=apply(c,base,"retain",retained+[pin,requirement])
    ws=apply(c,ws,"wrap",function(ids,client,"wrap",call(owner),True))
    ids=dict(ids,wrap=ws["identities"]["wrap"])
    checks=verify(c,ws,ids,"wrap")
    pub=publish(c,ws)
    print(client,pub["version_hash"],ids["wrap"],flush=True)
    return ids,pub,checks


def replay(c,work,ids,pub,checks):
    owner=pub["package_name"]
    key="wrap" if owner.endswith("client") else "relay"
    path=work/owner/"checkout"/owner
    restored=c.call("import_package",dict(path=str(path)))
    assert (restored["version_hash"],restored["imports"])==(pub["version_hash"],pub["imports"])
    ws=c.call("open_workspace",dict(package_name=owner))
    assert verify(c,ws,ids,key)==checks
    raw=c.call("inspect_spg",dict(package_name=owner,mode="raw",include_record_graph=True))
    for name in (["step",key] if key=="relay" else [key]):
        impl=ids[name]
        row=raw["tables"]["functions"][impl]
        text=row["canonicalBody"]
        assert "origin" in text and ("peer" in text or "saved" in text)
        assert row["bodyHash"]==digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert impl==digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"],provided_contract_hash=ids["mapping"],**TARGET))
        edges={(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"] if e["source"]["key"]==impl}
        assert ("ProvidedContract",ids["mapping"]) in edges
        if name!="step":
            assert ("RequiredContract",ids["mapping"]) in edges
            assert (("Callee",ids["step"]) if key=="relay" else ("Import",owner[:-6]+":native_package")) in edges
        ws=apply(c,ws,"again"+name,function(ids,owner,name,text,name!="step")[:1])
        assert ws["identities"][name]==impl
    for level in (0,3):
        built=c.call("build_package",dict(package_name=owner,target="linux-x86_64",optimize=bool(level)))
        assert built["verification_status"]=="unchecked"
        entry=built["exports"][owner+"."+key]
        code=f"""
fn main() {{
    use llmlang_native::{{Record_{ids["cell"]} as Cell, Record_{ids["start"]} as Start}};
    for (a,b,c,d) in [(-2,1,-9,7),(-1,7,-6,0),(i32::MIN,0,-1,i32::MAX)] {{
        let origin=Start{{left:Cell{{x:a}},right:Cell{{x:b}}}};
        let peer=Start{{left:Cell{{x:c}},right:Cell{{x:d}}}};
        let audit=Start{{left:Cell{{x:-8}},right:Cell{{x:88}}}};
        let out=llmlang_native::{entry}(&audit,&peer,origin);
        assert_eq!((out.left.x,out.right.x),EXPECTED);
        assert_eq!((peer.left.x,peer.right.x,audit.left.x,audit.right.x),(c,d,-8,88));
        AFTER
    }}
}}"""
        expected="(a.checked_add(1).unwrap(),d)" if "finish" in ids else "(a,b)"
        code=code.replace("EXPECTED",expected)
        use="assert_eq!(origin.left.x,a);"
        run_native_witness(work,built,level,owner,code.replace("AFTER",use if "finish" in ids else ""))
        if "finish" not in ids:
            run_native_witness(work,built,level,owner+"reuse",code.replace("AFTER","drop(origin);"),
                               expected_error="use of moved value")


def run(binary,work,store):
    packages=[]
    with session(binary,work/"author",store) as c:
        for mode in (False,True):
            provider=author(c,mode)
            packages.extend((provider,imported(c,*provider[:2])))
        for _,pub,_ in packages:
            clean_git_package(work/pub["package_name"],pub)
    with session(binary,work/"cold",store) as c:
        for package in packages:
            replay(c,work,*package)
        for provider in packages[::2]:
            refuse(c,*provider)
        counterexamples(c)
        repin(c,binary,work,store,*packages[2:])
    print(store,"passed",flush=True)


def refuse(c,ids,pub,_):
    owner=pub["package_name"]
    linear=owner=="linear"
    ws=c.call("open_workspace",dict(package_name=owner))
    for label,body in [
        ("duplicate",call(owner).replace("&*audit","&*peer")),
        ("ownerloan",call(owner).replace("&*audit","&*origin")),
        ("mode",call(owner).replace("&*peer","peer")),
        ("moved",call(owner).replace("&*audit","origin")),
        ("exclusive",call(owner).replace("&*audit","&mut *audit")),
    ]:
        apply(c,ws,label,function(ids,owner,"bad",body,True)[:1],succeeds=False)
    if linear:
        for label,body in [
            ("wrongowner","{ return peer; }"),
            ("stale","{ let saved = origin; return origin; }"),
            ("twice","{ let saved = origin; let live = origin; return live; }"),
            ("extract","{ return origin.left; }"),
            ("copy",BODY.replace("OUT",ids["start"])),
            ("after","{ let saved = origin; let x = origin.left.x; return saved; }"),
        ]:
            apply(c,ws,label,function(ids,owner,"bad",body)[:1],succeeds=False)
    else:
        for label,body in [
            ("wrongpin",BODY.replace("CELL",ids["celllayout"])),
            ("path",BODY.replace("peer.right.x","peer.x")),
            ("width",BODY.replace("1i32","1u32")),
        ]:
            apply(c,ws,label,function(ids,owner,"bad",body)[:1],succeeds=False)
    changed="{ return origin; }" if linear else BODY.replace("origin.left.x + 1i32","1i32 + origin.left.x")
    stale=function(ids,owner,"step",changed)
    stale[2]["expected_implementation"]=ids["step"]
    assert "no longer matches" in apply(c,ws,"direct",stale,succeeds=False)["message"]
    claim=TRANSFER.replace("origin.right","audit.right") if linear else CLAIM.replace("peer.right","audit.right")
    other=dict(op="put_contract",id="other",rules=[dict(kind="ensures",predicate=claim)])
    wrong=function(dict(ids,mapping=local("other")),owner,"bad",call(owner),True)
    apply(c,ws,"promise",[other,*wrong],succeeds=False)
    if not linear:
        bad=function(ids,owner,"relay","{ return mixed::step(&*audit, origin, &*peer); }",True)
        bad[2]["expected_implementation"]=ids["relay"]
        ws=apply(c,ws,"swap",bad)
        r=c.call("verify_workspace",scope(ws))["report"]
        rows=[x for x in r["report"]["record_result_checks"] if x["status"]=="REJECTED"]
        assert not r["ok"] and rows and all(x["implementation_hash"]==ws["identities"]["relay"]
            and x["arguments"]["peer.right.x"]!=x["arguments"]["audit.right.x"] for x in rows)
        assert c.call("commit_workspace",scope(ws),succeeds=False)["code"]=="VerificationFailed"


def counterexamples(c):
    for owner,body,promise in [
        ("sibling",BODY.replace("peer.right.x","peer.left.x"),CLAIM),
        ("falseowner",MOVE,TRANSFER.replace("origin.right","peer.right")),
        ("overflow",BODY.replace("origin.left.x + 1i32","(origin.left.x - 1i32) + 1i32"),CLAIM.replace(" + 1","")),
        ("finalstate",BODY,CLAIM),
    ]:
        ops=defs(owner,body==MOVE,promise)
        if owner=="finalstate":
            ops=declarations(owner,promise,bounded=False)
        ws=apply(c,create(c,owner),"defs",ops)
        ids=ws["identities"].copy()
        ws=apply(c,ws,"step",function(ids,owner,"step",body))
        step=ws["identities"]["step"]
        ws=apply(c,ws,"relay",function(ids,owner,"relay",call(owner),True))
        r=c.call("verify_workspace",scope(ws))["report"]
        assert not r["ok"]
        bad=[x for x in r["report"].get("state_construction_checks",[]) if x["status"]=="REJECTED"]
        failed=[x for x in r["report"]["record_result_checks"] if x["status"]=="REJECTED"]
        if owner=="finalstate":
            assert not failed and len(bad)==1 and bad[0]["component_path"]==[]
            assert bad[0]["state"]["left.x"]>bad[0]["state"]["right.x"]
        else:
            assert {x["kind"] for x in failed}=={"body_conformance","public_refinement","call_refinement"}
            assert all(x["implementation_hash"]==step for x in failed)
            if owner=="overflow":
                assert bad and all(x["arguments"]["origin.left.x"]==-2147483648 and x["result"]==x["expected"] for x in failed)
            if owner=="falseowner":
                assert all(x["arguments"]["origin.right.x"]!=x["arguments"]["peer.right.x"] for x in failed)
        print(owner,(failed or bad)[0]["arguments"],flush=True)
        assert c.call("commit_workspace",scope(ws),succeeds=False)["code"]=="VerificationFailed"


def repin(c,binary,work,store,provider,client):
    # A shorter move chain satisfies the same public equations. Selection
    # and ownership evidence must still change under an unchanged wrapper.
    ids,initial,prior=client
    selected=provider[1]
    with session(binary,work/"replacement",store) as other:
        changed,replacement,_=author(other,True,"{ return origin; }")
    assert changed["step"]!=ids["step"] and changed["relay"]!=ids["relay"]
    c.call("import_package",dict(path=replacement["package_path"],
        expected_current={k:selected[k] for k in ("version_hash","imports")}))
    old=c.call("open_workspace",dict(package_name="linearclient"))
    stale=c.call("build_package",dict(package_name="linearclient",target="linux-x86_64",optimize=False),succeeds=False)
    assert stale["code"]=="MissingDependency",stale
    pin=dict(op="put_import",type="native_package",library="linear",version=replacement["version_hash"])
    wrapper=function(ids,"linearclient","wrap",call("linear"),True)[0]
    ws=apply(c,old,"repin",[pin,wrapper])
    assert ws["identities"]["wrap"]==ids["wrap"]
    after=verify(c,ws,dict(changed,wrap=ids["wrap"]),"wrap")

    def context(checks):
        row,=[x for x in checks if x["implementation_hash"]==ids["wrap"] and x["kind"]=="body_conformance"]
        return row["context_hash"],row["typed_paths"]["selected_call"]["obligation_hash"]

    assert all(a!=b for a,b in zip(context(prior),context(after)))
    revised=publish(c,ws)
    assert revised["version_hash"]==initial["version_hash"] and revised["imports"]!=initial["imports"]
    print("repin",context(prior),context(after),flush=True)


if __name__=="__main__":
    with TemporaryDirectory() as root:
        for store in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(),Path(root)/store,store)
