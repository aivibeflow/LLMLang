"""Typed record_result paths through independent proof and selected call jobs."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys
from unified_multiple_parents import (TARGET, apply, clean_git_package, create, declaration, digest, local,
    public_function, publish, run_native_witness, scope, session)

PROMISE="record_result(left.x = input.left.x + 1, right.x = input.right.x)"
BODY="{ Record_OUT { left: Record_CELL { x: input.left.x + 1i32 }, right: Record_CELL { x: input.right.x } } }"


def defs(owner, pair=None, promise=PROMISE, embedded=False):
    yield dict(op="put_contract",id="mapping",rules=[dict(kind="ensures",predicate=promise)])
    cell=declaration(owner,"cell","x")
    cell[1]["fields"][0]["type"]="I32"
    cell[1]["copy_policy"]="copyable"
    cell[0]["state_signature"]["roles"][0]["shape"]["fields"][0]["type"]="I32"
    cell[0]["rules"][0]["check_boundary"]="write"
    cell[0]["rules"][0]["predicate"]["right"]["value"]=-2147483648
    yield from cell
    def field(side):
        return dict(op="field",state="current",role="self",path=[side,"x"])
    for name in ("start","finish"):
        record=declaration(owner,name,"unused",[("left","cell"),("right","cell")])
        record[1].update(copy_policy="copyable",fields=[])
        if embedded:
            record[1]["parents"]=[]
            record[1]["fields"]=[dict(name=k,type=dict(struct_impl_hash=local("cell"))) for k in ("left","right")]
        record[0]["state_signature"]["roles"][0]["shape"]["fields"]=[
            dict(path=[k,"x"],type="I32") for k in ("left","right")]
        pred=dict(op="binary",operator="lt" if name=="start" else "le",left=field("left"),right=field("right"))
        if pair and name=="start":
            def fixed(side,val):
                return dict(op="binary",operator="eq",left=field(side),right=dict(op="int",value=val))
            pred=dict(op="binary",operator="and",left=fixed("left",pair[0]),right=fixed("right",pair[1]))
        record[0]["rules"][0]["predicate"]=pred
        yield from record


def function(ids,owner,key,body=BODY):
    ty=lambda name:'{"struct_impl_hash":"'+ids[name]+'"}'
    sig=f'(input: {ty("start")}) -> {ty("finish")}'
    ops=public_function(owner,key,sig,body.replace("OUT",ids["finish"]).replace("CELL",ids["cell"]))
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    ops[0]["provided_contract"]=ops[1]["public_contract"]=ids["mapping"]
    return ops


def verify(c,ws,ids,caller=None):
    res=c.call("verify_workspace",scope(ws))["report"]
    r=res["report"]
    assert res["ok"],str(r)[:1600]
    construction=r["state_construction_checks"]
    assert sorted((row["component_path"],row["check_boundary"]) for row in construction)==[
        ([],"operation_exit"),(["left"],"write"),(["right"],"write")]
    checks=r["record_result_checks"]
    provider=[row for row in checks if row["implementation_hash"]==ids["step"]]
    assert any(row["kind"]=="body_conformance" for row in provider)
    for row in checks:
        paths=row["typed_paths"]
        assert row["status"]=="VERIFIED" and row["contract_hash"]==ids["mapping"]
        assert paths["inputs"]=={"input.left.x":"I32","input.right.x":"I32"}
        assert paths["result"]=={"left.x":"I32","right.x":"I32"}
        for key,root in (("input","start"),("result","finish")):
            scopes=paths["premises"][key]
            assert sorted(s["component_path"] for s in scopes)==[[],["left"],["right"]]
            for s in scopes:
                part="cell" if s["component_path"] else root
                assert s["layout_hash"]==ids[part+"layout"] and s["type_hash"]==ids[part+"type"]
                assert s["contract_hash"]==ids[part+"rules"]
    if caller:
        selected=[row for row in checks if row["implementation_hash"]==ids[caller]]
        assert {row["kind"] for row in selected}=={"body_conformance","public_refinement"}
        for row in selected:
            ref=row["public_result_call"]
            assert ref["callee_impl_hash"]==ids["step"] and ref["argument_slots"]==[0]
            assert ref["required_contract_hash"]==ids["mapping"]
            assert any(p["kind"]=="call_refinement" and
                p["typed_paths"]["selected_call"]==row["typed_paths"]["selected_call"] for p in provider)
    return checks


def rejected(c):
    for owner,pair,body in [
        ("wrong",(-2,7),BODY.replace("input.left.x + 1i32","input.left.x").replace("input.right.x","input.right.x + 1i32")),
        ("finalstate",(7,7),BODY),
        ("overflow",(2147483647,2147483647),BODY.replace("input.left.x + 1i32","(input.left.x + 1i32) - 1i32")),
        ("target",(-2,7),BODY.replace("input.right.x","input.left.x + 1i32")),
    ]:
        promise=PROMISE.replace(" + 1","") if owner=="overflow" else PROMISE
        ws=apply(c,create(c,owner),"defs",list(defs(owner,pair,promise,embedded=owner=="target")))
        ids=ws["identities"]
        ws=apply(c,ws,"step",function(ids,owner,"step",body))
        impl=ws["identities"]["step"]
        ws=apply(c,ws,"call",function(ids,owner,"relay","{ "+owner+"::step(input) }"))
        result=c.call("verify_workspace",scope(ws))["report"]
        assert not result["ok"]
        r=result["report"]
        bad=[x for x in r["state_construction_checks"] if x["status"]=="REJECTED"]
        rows=r["record_result_checks"]
        print(owner,[(x["component_path"],x.get("state")) for x in bad],
              [(x["kind"],x.get("arguments")) for x in rows if x["status"]=="REJECTED"],flush=True)
        if owner=="finalstate":
            assert [x["component_path"] for x in bad]==[[]]
            assert bad[0]["arguments"]=={"input.left.x":7,"input.right.x":7}
            assert bad[0]["state"]=={"left.x":8,"right.x":7}
            assert all(x["status"]=="VERIFIED" for x in rows)
        else:
            assert bool(bad)==(owner=="overflow")
            failures=[x for x in rows if x["status"]=="REJECTED"]
            assert {x["kind"] for x in failures}=={"body_conformance","public_refinement","call_refinement"}
            assert all(x["implementation_hash"]==impl and x["arguments"]=={
                "input.left.x":pair[0],"input.right.x":pair[1]} for x in failures)
            assert all((x["result"]==x["expected"])==(owner=="overflow") for x in failures)
        assert c.call("commit_workspace",scope(ws),succeeds=False)["code"]=="VerificationFailed"


def native(c,work,ids,owner,key):
    for level in (0,3):
        built=c.call("build_package",dict(package_name=owner,target="linux-x86_64",optimize=bool(level)))
        entry=built["exports"][owner+"."+key]
        run_native_witness(work,built,level,owner,f"""
fn main() {{
    use llmlang_native::{{Record_{ids["cell"]} as Cell, Record_{ids["start"]} as Start}};
    for (x,y) in [(-2,7),(-2,-1),(i32::MIN,0),(i32::MAX-1,i32::MAX)] {{
        let input=Start{{left:Cell{{x}},right:Cell{{x:y}}}};
        let out=llmlang_native::{entry}(input);
        assert_eq!((out.left.x,out.right.x),(x.checked_add(1).unwrap(),y));
        assert_eq!((input.left.x,input.right.x),(x,y));
    }}
}}""")


def replay(c,work,ids,pub,key,checks):
    owner=pub["package_name"]
    saved=work/owner/"checkout"/owner
    restored=c.call("import_package",dict(path=str(saved)))
    assert restored["version_hash"]==pub["version_hash"] and restored["imports"]==pub["imports"]
    ws=c.call("open_workspace",dict(package_name=owner))
    assert verify(c,ws,ids,key)==checks
    raw=c.call("inspect_spg",dict(package_name=owner,mode="raw",include_record_graph=True))
    for name in ([key,"step"] if owner=="pairs" else [key]):
        impl=ids[name]
        row=raw["tables"]["functions"][impl]
        assert row["bodyHash"]==digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert impl==digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"],provided_contract_hash=ids["mapping"],**TARGET))
        edges={(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"] if e["source"]["key"]==impl}
        assert ("ProvidedContract",ids["mapping"]) in edges
        if name!="step":
            assert ("RequiredContract",ids["mapping"]) in edges
            assert (("Callee",ids["step"]) if owner=="pairs" else ("Import","pairs:native_package")) in edges
        else:
            assert "input.left.x" in row["canonicalBody"] and "input.right.x" in row["canonicalBody"]
        ws=apply(c,ws,"again_"+name,function(ids,owner,name,row["canonicalBody"])[:1])
        assert ws["identities"][name]==impl
    native(c,work,ids,owner,key)


def repin(c,ids,prior,original,pub,binary,work,store):
    body=BODY.replace("input.left.x + 1i32","1i32 + input.left.x")
    ops=function(ids,"pairs","step",body)
    # A direct edge pins the implementation. Keeping the old caller
    # when changing the selected provider must fail.
    before=c.call("open_workspace",dict(package_name="pairs"))
    ops[2]["expected_implementation"]=ids["step"]
    err=apply(c,before,"stale_direct",ops,succeeds=False)
    assert "no longer matches" in err["message"],err
    with session(binary,work/"replacement",store) as other:
        ws=apply(other,create(other,"pairs"),"defs",list(defs("pairs")))
        changed=apply(other,ws,"provider",function(ids,"pairs","step",body))
        fresh=dict(ids,step=changed["identities"]["step"])
        changed=apply(other,changed,"direct",function(ids,"pairs","forward","{ pairs::step(input) }"))
        fresh["forward"]=changed["identities"]["forward"]
        assert fresh["step"]!=ids["step"] and fresh["forward"]!=ids["forward"]
        verify(other,changed,fresh,"forward")
        replacement=publish(other,changed)
    c.call("import_package",dict(path=replacement["package_path"],
        expected_current={k:pub[k] for k in ("version_hash","imports")}))
    old=c.call("open_workspace",dict(package_name="client"))
    stale=c.call("build_package",dict(package_name="client",target="linux-x86_64",optimize=False),succeeds=False)
    assert stale["code"]=="MissingDependency",stale
    pin=dict(op="put_import",type="native_package",library="pairs",version=replacement["version_hash"])
    ws=apply(c,old,"repin",[pin,function(ids,"client","wrap","{ return pairs::step(input); }")[0]])
    assert ws["identities"]["wrap"]==ids["wrap"]
    after=verify(c,ws,fresh,"wrap")
    def context(checks):
        return next((r["context_hash"],r["typed_paths"]["selected_call"]["obligation_hash"]) for r in checks
                    if r["implementation_hash"]==ids["wrap"] and r["kind"]=="body_conformance")
    assert all(x!=y for x,y in zip(context(prior),context(after)))
    revised=publish(c,ws)
    assert revised["version_hash"]==original["version_hash"] and revised["imports"]!=original["imports"]
    print("repin",replacement["version_hash"],fresh["step"],context(prior),context(after),flush=True)

    return replacement,revised,after


def invalid(c):
    for i,promise in enumerate([
        PROMISE.replace("left.x =","wrong.x ="),PROMISE.replace("left.x =","right.x ="),
        PROMISE.replace("input.left.x","input.x"),PROMISE.replace("input.left.x","input.left.z"),
        PROMISE.replace(" + 1"," + 1u32"),PROMISE.replace(", right.x = input.right.x",""),
    ]):
        owner=f"invalid{i}"
        ws=apply(c,create(c,owner),"defs",list(defs(owner,promise=promise)))
        err=apply(c,ws,"step",function(ws["identities"],owner,"step"),succeeds=False)
        assert "record_result" in err["message"],err
    for name,change in [("linear","copy"),("incorrect","width"),("binding","pin")]:
        operations=list(defs(name))
        if change=="copy":
            for op in operations:
                if op["op"]=="put_structure":
                    op["copy_policy"]="forbidden"
        ws=apply(c,create(c,name),"defs",operations)
        body=BODY
        if change=="width":
            body=body.replace("1i32","1i64")
        elif change=="pin":
            body=body.replace("CELL",ws["identities"]["finish"])
        apply(c,ws,"typed",function(ws["identities"],name,"step",body),succeeds=False)
    ws=apply(c,create(c,"inside"),"defs",list(defs("inside",embedded=True)))
    ids=ws["identities"].copy()
    ws=apply(c,ws,"step",function(ids,"inside","step"))
    ids["step"]=ws["identities"]["step"]
    verify(c,ws,ids)
    publish(c,ws)
    # A public mapping of the right leaf to a different value cannot
    # discharge a wrapper promising right preservation.
    owner="unpromised"
    ws=apply(c,create(c,owner),"defs",list(defs(owner,promise=PROMISE.replace(
        "input.right.x","input.left.x + 1"))))
    ops=function(ws["identities"],owner,"step",BODY.replace("input.right.x","input.left.x + 1i32"))
    ids=ws["identities"].copy()
    ws=apply(c,ws,"step",ops)
    ids["step"]=ws["identities"]["step"]
    verify(c,ws,ids)
    strengthened=dict(op="put_contract",id="strong",rules=[dict(kind="ensures",predicate=PROMISE)])
    caller=function(dict(ids,mapping=local("strong")),owner,"wrap","{ unpromised::step(input) }")
    apply(c,ws,"strong",[strengthened,*caller],succeeds=False)


def flat(c,work):
    owner="signed"
    definitions=list(defs(owner,promise="record_result(x = amount)"))[:6]
    ws=apply(c,create(c,owner),"defs",definitions)
    ids=ws["identities"]
    cell='{"struct_impl_hash":"'+ids["cell"]+'"}'
    def ops(name,signature,body):
        items=public_function(owner,name,signature.replace("C",cell),body.replace("CELL",ids["cell"]))
        items[0]["provided_contract"]=items[1]["public_contract"]=ids["mapping"]
        items[0].update(TARGET)
        items[2].update(TARGET)
        return items
    make=ops("make","(amount: I32) -> C","{ Record_CELL { x: amount } }")
    store=ops("store","(p: C, amount: I32, other: I32) -> C","{ p.x = amount; return p; }")
    ws=apply(c,ws,"functions",make+store)
    sig="(p: C, other: I32, amount: I32) -> C"
    good=ops("relay",sig,"{ signed::store(p, amount, other) }")
    draft=apply(c,ws,"good",good)
    report=c.call("verify_workspace",scope(draft))["report"]
    assert report["ok"],str(report)[:800]
    checks=report["report"]["record_result_checks"]
    assert len(checks)==7 and all(row["typed_paths"]["result"]=={"x":"I32"} for row in checks)
    publish(c,draft)
    changed=c.call("open_workspace",dict(package_name=owner))
    bad=ops("relay",sig,"{ signed::store(p, other, amount) }")
    bad[2]["expected_implementation"]=draft["identities"]["relay"]
    wrong=apply(c,changed,"swap",bad)
    result=c.call("verify_workspace",scope(wrong))["report"]
    assert not result["ok"]
    rows=[r for r in result["report"]["record_result_checks"] if r["status"]=="REJECTED"]
    assert rows and all(r["arguments"]["amount"]!=r["arguments"]["other"] for r in rows)
    c.call("commit_workspace",scope(wrong),succeeds=False)
    for level in (0,3):
        built=c.call("build_package",dict(package_name=owner,target="linux-x86_64",optimize=bool(level)))
        entry=built["exports"][owner+".relay"]
        constructor=built["exports"][owner+".make"]
        run_native_witness(work,built,level,owner,f"""
fn main() {{
    for n in [i32::MIN,-1,0,1,i32::MAX] {{
        let cell=llmlang_native::{constructor}(-7);
        assert_eq!(llmlang_native::{entry}(cell,15,n).x,n);
    }}
}}""")


def author(binary,work,store):
    with session(binary,work/"author",store) as c:
        ws=apply(c,create(c,"pairs"),"defs",list(defs("pairs")))
        ids=ws["identities"].copy()
        ops=function(ids,"pairs","step")
        ws=apply(c,ws,"step",ops)
        ids["step"]=ws["identities"]["step"]
        verify(c,ws,ids)
        call="{ return pairs::step(input); }"
        ws=apply(c,ws,"forward",function(ids,"pairs","forward",call))
        ids["forward"]=ws["identities"]["forward"]
        first=verify(c,ws,ids,"forward")
        pub=publish(c,ws)
        print(pub["version_hash"],ids["step"],ids["forward"],flush=True)
        requirement=dict(ops[1],public_contract=local("mapping"))
        pin=dict(op="put_import", type="native_package",library="pairs",version=pub["version_hash"])
        retained=[op for op in defs("pairs") if op["op"]!="bind_structure"]
        base=create(c,"client")
        apply(c,base,"stale",retained+[dict(pin,version="e"*64),requirement],succeeds=False)
        apply(c,base,"nolayout",[o for o in retained if o.get("id")!="finishtype"]+[pin,requirement],succeeds=False)
        ws=apply(c,base,"retain",retained+[pin,requirement])
        ws=apply(c,ws,"wrap",function(ids,"client","wrap",call))
        ids["wrap"]=ws["identities"]["wrap"]
        after=verify(c,ws,ids,"wrap")
        second=publish(c,ws)
        print(second["version_hash"],ids["wrap"],ids["mapping"],flush=True)
        for package in (pub,second):
            clean_git_package(work/package["package_name"],package)
    return ids,pub,second,first,after


def run(binary,work,store):
    ids,pub,second,first,after=author(binary,work,store)
    with session(binary,work/"cold",store) as c:
        replay(c,work,ids,pub,"forward",first)
        replay(c,work,ids,second,"wrap",after)
        repin(c,ids,after,second,pub,binary,work,store)
        invalid(c)
        rejected(c)
        flat(c,work)


if __name__=="__main__":
    with TemporaryDirectory() as root:
        for backend in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(),Path(root)/backend,backend)
