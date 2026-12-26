"""Repeated inherited paths on two independent copyable or shared inputs."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from unified_typed_paths import (TARGET, apply, clean_git_package, create, defs, digest,
    local, public_function, publish, run_native_witness, scope, session)

CLAIM = "record_result(left.x = origin.left.x + 1, right.x = peer.right.x)"
BODY = "{ Record_OUT { left: Record_CELL { x: origin.left.x + 1i32 }, right: Record_CELL { x: peer.right.x } } }"


def declarations(owner, promise=CLAIM, bounded=True):
    ops = list(defs(owner,promise=promise))
    if bounded:
        # Each source straddles zero. Only origin justifies the increment
        # and only peer supplies the preserved right leaf.
        start = next(o for o in ops if o.get("id")=="startrules")
        rule = start["rules"][0]
        pred = rule["predicate"]
        zero = dict(op="int", value=0)
        rule["predicate"] = dict(op="binary",operator="and",
            left=dict(pred,right=zero),right=dict(pred,left=zero,operator="le"))
    return ops


def function(ids, owner, name, shared, body=BODY, relay=False):
    source = '{"struct_impl_hash":"'+ids["start"]+'"}'
    if shared:
        source = '{"borrow":"shared","type":'+source+'}'
    result = '{"struct_impl_hash":"'+ids["finish"]+'"}'
    order = ("peer","origin") if relay else ("origin","peer")
    sig = "("+", ".join(n+": "+source for n in order)+") -> "+result
    body = body.replace("OUT",ids["finish"]).replace("CELL",ids["cell"])
    ops = public_function(owner,name,sig,body)
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["mapping"]
    return ops


def call(owner,shared,reverse=False):
    args = ["origin","peer"]
    if reverse:
        args.reverse()
    return "{ return "+owner+"::step("+", ".join(("&*" if shared else "")+k for k in args)+"); }"


def verify(c,ws,ids,key):
    result = c.call("verify_workspace",scope(ws))["report"]
    assert result["ok"],str(result)[:900]
    r = result["report"]
    assert sorted((x["component_path"],x["check_boundary"]) for x in r["state_construction_checks"]) == [
        ([],"operation_exit"),(["left"],"write"),(["right"],"write")]
    checks = r["record_result_checks"]
    for x in checks:
        assert x["status"]=="VERIFIED" and x["contract_hash"]==ids["mapping"]
        paths = x["typed_paths"]
        assert paths["inputs"] == {f"{arg}.{side}.x":"I32" for arg in ("origin","peer") for side in ("left","right")}
        assert paths["result"] == {"left.x":"I32","right.x":"I32"}
        premises = paths["premises"]
        assert sorted((p["argument_name"],p["component_path"]) for p in premises["input"]) == [
            (arg,path) for arg in ("origin","peer") for path in ([],["left"],["right"])]
        for role,pin in [("input","start"),("result","finish")]:
            for p in premises[role]:
                name = "cell" if p["component_path"] else pin
                assert (p["struct_impl_hash"],p["layout_hash"],p["type_hash"],p["contract_hash"]) == tuple(
                    ids[name+suffix] for suffix in ("","layout","type","rules"))
        if x["implementation_hash"]==ids[key]:
            ref=x["public_result_call"]
            assert ref["argument_slots"]==[1,0] and ref["callee_impl_hash"]==ids["step"]
            assert ref["required_contract_hash"]==ids["mapping"]
            assert any(y["kind"]=="call_refinement" and y["implementation_hash"]==ids["step"]
                       and y["typed_paths"]["selected_call"]==paths["selected_call"] for y in checks)
    assert {x["kind"] for x in checks if x["implementation_hash"]==ids[key]}=={"body_conformance","public_refinement"}
    return checks


def author(c,shared):
    owner = "loans" if shared else "values"
    ws=apply(c,create(c,owner),"defs",declarations(owner))
    ids=ws["identities"].copy()
    step=function(ids,owner,"step",shared)
    ws=apply(c,ws,"step",step)
    ids.update(ws["identities"])
    ws=apply(c,ws,"relay",function(ids,owner,"relay",shared,call(owner,shared),True))
    ids.update(ws["identities"])
    checks=verify(c,ws,ids,"relay")
    pub=publish(c,ws)
    print(owner,pub["version_hash"],ids["step"],ids["relay"],flush=True)
    return ids,pub,checks


def replay(c,work,ids,pub,checks,shared,key):
    owner=pub["package_name"]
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
        assert "origin" in text and "peer" in text
        assert row["bodyHash"]==digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert impl==digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"],provided_contract_hash=ids["mapping"],**TARGET))
        edges={(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"] if e["source"]["key"]==impl}
        assert ("ProvidedContract",ids["mapping"]) in edges
        if name!="step":
            assert ("RequiredContract",ids["mapping"]) in edges
            assert (("Callee",ids["step"]) if key=="relay" else ("Import","values:native_package")) in edges
        ws=apply(c,ws,"again"+name,function(ids,owner,name,shared,text,name!="step")[:1])
        assert ws["identities"][name]==impl
    for level in (0,3):
        built=c.call("build_package",dict(package_name=owner,target="linux-x86_64",optimize=bool(level)))
        assert built["verification_status"]=="unchecked"
        entry=built["exports"][owner+"."+key]
        actual="&peer,&origin" if shared else "peer,origin"
        run_native_witness(work,built,level,owner,f"""
fn main() {{
    use llmlang_native::{{Record_{ids["cell"]} as Cell, Record_{ids["start"]} as Start}};
    for (a,b,c,d) in [(-2,1,-9,7),(-1,7,-6,0),(i32::MIN,0,-1,i32::MAX)] {{
        let origin=Start{{left:Cell{{x:a}},right:Cell{{x:b}}}};
        let peer=Start{{left:Cell{{x:c}},right:Cell{{x:d}}}};
        let out=llmlang_native::{entry}({actual});
        assert_eq!((out.left.x,out.right.x),(a.checked_add(1).unwrap(),d));
        assert_eq!((origin.left.x,origin.right.x,peer.left.x,peer.right.x),(a,b,c,d));
    }}
}}""")


def run(binary,work,store):
    with session(binary,work/"author",store) as c:
        values=author(c,False)
        loans=author(c,True)
        ids,pub,_=values
        requirement=dict(function(ids,"values","step",False)[1],public_contract=local("mapping"))
        pin=dict(op="put_import",type="native_package",library="values",version=pub["version_hash"])
        retained=[op for op in declarations("values") if op["op"]!="bind_structure"]
        base=create(c,"client")
        apply(c,base,"stale",retained+[dict(pin,version="e"*64),requirement],succeeds=False)
        apply(c,base,"nolayout",[o for o in retained if o.get("id")!="finishtype"]+[pin,requirement],succeeds=False)
        ws=apply(c,base,"retain",retained+[pin,requirement])
        ws=apply(c,ws,"wrap",function(ids,"client","wrap",False,call("values",False),True))
        ids=dict(ids,wrap=ws["identities"]["wrap"])
        checks=verify(c,ws,ids,"wrap")
        client=(ids,publish(c,ws),checks)
        for _,package,_ in (values,loans,client):
            clean_git_package(work/package["package_name"],package)
    with session(binary,work/"cold",store) as c:
        replay(c,work,*values,False,"relay")
        replay(c,work,*loans,True,"relay")
        replay(c,work,*client,False,"wrap")
        negatives(c,values[0],False)
        negatives(c,loans[0],True)
        counterexamples(c)
        repin(c,binary,work,store,values,client)
    print(store,"passed",flush=True)


def negatives(c,ids,shared):
    owner="loans" if shared else "values"
    def fresh():
        return c.call("open_workspace",dict(package_name=owner))
    ws=fresh()
    for label,body in [
        ("unknown",BODY.replace("peer.right.x","peer.x")),
        ("path",BODY.replace("origin.left.x","origin.left")),
        ("width",BODY.replace("1i32","1u32")),
        ("wrongpin",BODY.replace("CELL",ids["startlayout"])),
        ("upcast","{ origin.left }"),
    ]:
        apply(c,ws,label,function(ids,owner,"bad",shared,body)[:1],succeeds=False)
    for label,body in [
        ("alias",call(owner,shared).replace("peer","origin")),
        ("mode",call(owner,shared).replace("&*","") if shared else call(owner,True)),
    ]:
        apply(c,ws,label,function(ids,owner,"bad",shared,body,True)[:1],succeeds=False)
    changed=function(ids,owner,"step",shared,BODY.replace("origin.left.x + 1i32","1i32 + origin.left.x"))
    changed[2]["expected_implementation"]=ids["step"]
    assert "no longer matches" in apply(c,ws,"repin",changed,succeeds=False)["message"]
    other=dict(op="put_contract",id="other",rules=[dict(kind="ensures",predicate=CLAIM.replace("peer.right","origin.right"))])
    wrong=function(dict(ids,mapping=local("other")),owner,"bad",shared,call(owner,shared),True)
    apply(c,ws,"stronger",[other,*wrong],succeeds=False)
    swapped=function(ids,owner,"relay",shared,call(owner,shared,True),True)
    swapped[2]["expected_implementation"]=ids["relay"]
    bad=apply(c,fresh(),"swap",swapped)
    r=c.call("verify_workspace",scope(bad))["report"]
    assert not r["ok"]
    failures=[x for x in r["report"]["record_result_checks"] if x["status"]=="REJECTED"]
    assert failures and all(x["implementation_hash"]==bad["identities"]["relay"] and
        x["result"]!=x["expected"] and x["public_result_call"]["argument_slots"]==[0,1] for x in failures)
    assert c.call("commit_workspace",scope(bad),succeeds=False)["code"]=="VerificationFailed"


def counterexamples(c):
    for owner,body,promise,bounded in [
        ("sibling",BODY.replace("peer.right.x","origin.right.x"),CLAIM,True),
        ("overflow",BODY.replace("origin.left.x + 1i32","(origin.left.x - 1i32) + 1i32"),
         CLAIM.replace(" + 1",""),True),
        ("invariant",BODY,CLAIM,False),
    ]:
        ws=apply(c,create(c,owner),"defs",declarations(owner,promise,bounded))
        ids=ws["identities"]
        ws=apply(c,ws,"step",function(ids,owner,"step",False,body))
        step=ws["identities"]["step"]
        ws=apply(c,ws,"relay",function(ids,owner,"relay",False,call(owner,False),True))
        r=c.call("verify_workspace",scope(ws))["report"]
        assert not r["ok"]
        bad=[x for x in r["report"]["state_construction_checks"] if x["status"]=="REJECTED"]
        failed=[x for x in r["report"]["record_result_checks"] if x["status"]=="REJECTED"]
        if owner=="invariant":
            assert not failed and len(bad)==1 and bad[0]["component_path"]==[]
            assert bad[0]["state"]["left.x"]>bad[0]["state"]["right.x"]
        else:
            assert {x["kind"] for x in failed}=={"body_conformance","public_refinement","call_refinement"}
            assert all(x["implementation_hash"]==step for x in failed)
            if owner=="overflow":
                assert bad and all(x["arguments"]["origin.left.x"]==-2147483648 and x["result"]==x["expected"] for x in failed)
            else:
                assert not bad and all(x["arguments"]["origin.right.x"]!=x["arguments"]["peer.right.x"] for x in failed)
        print(owner,(failed or bad)[0]["arguments"],flush=True)
        assert c.call("commit_workspace",scope(ws),succeeds=False)["code"]=="VerificationFailed"
    for name,op in [("linear","ownership"),("missing","mapping")]:
        ops=declarations(name, CLAIM.split(",")[0]+")" if op=="mapping" else CLAIM)
        if op=="ownership":
            next(o for o in ops if o.get("id")=="start")["copy_policy"]="forbidden"
        ws=apply(c,create(c,name),"defs",ops)
        apply(c,ws,"bad",function(ws["identities"],name,"step",False),succeeds=False)



def repin(c, binary, work, store, values, client):
    ids, initial, prior = client
    _, selected, _ = values
    body = BODY.replace("origin.left.x + 1i32","1i32 + origin.left.x")
    with session(binary,work/"replacement",store) as other:
        ws=apply(other,create(other,"values"),"defs",declarations("values"))
        ws=apply(other,ws,"step",function(ids,"values","step",False,body))
        fresh=dict(ids,step=ws["identities"]["step"])
        ws=apply(other,ws,"relay",function(ids,"values","relay",False,call("values",False),True))
        fresh["relay"]=ws["identities"]["relay"]
        assert fresh["step"]!=ids["step"] and fresh["relay"]!=ids["relay"]
        verify(other,ws,fresh,"relay")
        replacement=publish(other,ws)
    c.call("import_package",dict(path=replacement["package_path"],
        expected_current={k:selected[k] for k in ("version_hash","imports")}))
    old=c.call("open_workspace",dict(package_name="client"))
    failure=c.call("build_package",dict(package_name="client",target="linux-x86_64",optimize=False),succeeds=False)
    assert failure["code"]=="MissingDependency",failure
    pin=dict(op="put_import",type="native_package",library="values",version=replacement["version_hash"])
    wrapper=function(ids,"client","wrap",False,call("values",False),True)[0]
    ws=apply(c,old,"repin",[pin,wrapper])
    assert ws["identities"]["wrap"]==ids["wrap"]
    after=verify(c,ws,fresh,"wrap")

    def context(checks):
        row,=[x for x in checks if x["implementation_hash"]==ids["wrap"] and x["kind"]=="body_conformance"]
        return row["context_hash"],row["typed_paths"]["selected_call"]["obligation_hash"]

    assert all(a!=b for a,b in zip(context(prior),context(after)))
    revised=publish(c,ws)
    assert revised["version_hash"]==initial["version_hash"] and revised["imports"]!=initial["imports"]
    print("client",initial["version_hash"],ids["wrap"],ids["mapping"],flush=True)
    print("repin",replacement["version_hash"],fresh["step"],context(prior),context(after),flush=True)


if __name__=="__main__":
    with TemporaryDirectory() as root:
        for store in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(),Path(root)/store,store)
