"""One selected release follows a mixed-mode transfer over ordinary MCP."""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from mcp_e2e import local
from unified_mixed_relations import (
    MOVE, TARGET, apply, call, clean_git_package, create, digest, public_function,
    publish, run_native_witness, scope, session,
)
from unified_nested_cleanup import capture_compiler, reset, traced
from unified_parent_record import declaration, factory

PROMISE = ("record_result(left.amount = origin.left.amount, "
           "right.amount = origin.right.amount, pair_value = origin.pair_value)")
FAIL = """{
    let old = p.left.amount;
    p.left.amount = p.right.amount;
    if stop { return Err(23i32); }
    p.right.amount = old;
    Ok(p)
}"""


def definitions(promise):
    pair = declaration("nested","pair","pair_value",[("left","part"),("right","part")])
    pair[1]["cleanup"] = "release"
    if " + 1" in promise:
        # Force the signed maximum, so the proposed increment cannot fit.
        pair[0]["rules"][0]["predicate"].update(operator="eq",right=dict(op="int",value=2**63-1))
    return [dict(op="put_contract",id="plain",rules=[]),
            dict(op="put_contract",id="mapping",rules=[dict(kind="ensures",predicate=promise)]),
            *declaration("nested","part","amount"),*pair]


def function(ids,name,source,relay=False):
    record = '{"struct_impl_hash":"'+ids["pair"]+'"}'
    shared = '{"borrow":"shared","type":{"struct_impl_hash":"'+ids["part"]+'"}}'
    roles = dict(peer=shared,origin=record,audit=shared)
    order = ("audit","peer","origin") if relay else ("peer","origin","audit")
    sig = "("+", ".join(k+": "+roles[k] for k in order)+") -> "+record
    contract = ids["mapping"]
    if name=="attempt":
        sig = '(p: '+record+', stop: Bool) -> {"result":['+record+',"I32"]}'
        contract = ids["plain"]
    ops = public_function("nested",name,sig,source)
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = contract
    return ops


def author(c,promise=PROMISE):
    ws=apply(c,create(c,"nested"),"defs",definitions(promise))
    ids=ws["identities"].copy()
    amount=2**63-1 if " + 1" in promise else 5
    make=factory("nested",ids,total=amount)
    make[0]["canonical_body"]=make[0]["canonical_body"].replace("total:","pair_value:")
    for label,ops in [
        ("release",reset("pair",ids,amount if amount!=5 else 8)),("make",make),
        ("attempt",function(ids,"attempt",FAIL)),
        ("step",function(ids,"step",MOVE)),
        ("relay",function(ids,"relay",call("nested"),True)),
    ]:
        ws=apply(c,ws,label,ops)
        ids.update(ws["identities"])
    return ws,ids


def verify(c,ws,ids):
    r=c.call("verify_workspace",scope(ws))["report"]
    assert r["ok"],str(r)[:1300]
    report=r["report"]
    checks=report["record_result_checks"]
    states=[x for x in report["state_mutation_checks"] if x["implementation_hash"] in {ids[k] for k in ("pairrelease","relay","step","attempt")}]
    assert len(checks)==5 and len(states)==22,(len(checks),len(states))
    assert all(x["status"]=="VERIFIED" for x in checks+states)
    for key,slot in [("step",1),("relay",2)]:
        body=[x for x in checks if x["implementation_hash"]==ids[key]]
        assert sorted(x["kind"] for x in body)==sorted(["body_conformance","public_refinement"]+
            (["call_refinement"] if key=="step" else []))
        rows=[x for x in states if x["implementation_hash"]==ids[key]]
        assert len(rows)==8
        for x in body+rows:
            edge=x["transfer_release"]
            op=edge["selected"]
            assert edge==dict(owner=slot,selected=op,owner_exit="transfer",cleanup_sequence=[])
            assert op["component_path"]==[] and op["callee_impl_hash"]==ids["pairrelease"]
            assert op["required_contract_hash"]==op["provided_contract_hash"]==ids["plain"]
            assert (op["struct_impl_hash"],op["type_hash"],op["layout_hash"])==(
                ids["pair"],ids["pairtype"],ids["pairlayout"])
        for x in body:
            assert x["contract_hash"]==ids["mapping"]
            assert x["typed_paths"]["inputs"]=={f:"I64" for f in (
                "origin.left.amount","origin.right.amount","origin.pair_value","peer.amount","audit.amount")}
            if key=="step":
                flow=x["immutable_exits"]
                assert flow["moves"]==[[1,3],[3,4]] and flow["origins"]==[dict(exit="normal",transfer=4)]
            else:
                ref=x["public_result_call"]
                assert ref["callee_impl_hash"]==ids["step"] and ref["argument_slots"]==[1,2,0]
                assert ref["required_contract_hash"]==ids["mapping"]
    exits=[x for x in states if x["implementation_hash"]==ids["attempt"]]
    assert {x["exit"] for x in exits}=={"normal","early"}
    for x in exits:
        early=x["exit"]=="early"
        assert x["owner_exit"]==("destroy" if early else "transfer")
        assert x.get("error_code")==(23 if early else None)
        assert [k["callee_impl_hash"] for k in x["selected_cleanups"]]==[ids["pairrelease"]]
        assert x.get("cleanup_sequence")== (x["selected_cleanups"] if early else None)
    return checks


def negative(c,ws,ids):
    for name,body,relay in [
        ("twice","{ let saved = origin; return origin; }",False),
        ("read","{ let saved = origin; let a = origin.left.amount; return saved; }",False),
        ("drop","{ drop(origin); return origin; }",False),
        ("borrow","{ return peer; }",False),
        ("alias",call("nested").replace("&*audit","&*peer"),True),
        ("conflict",call("nested").replace("&*audit","&*origin"),True),
    ]:
        apply(c,ws,name,function(ids,"bad",body,relay)[:1],succeeds=False)
    wrong=reset("pair",ids,7)
    wrong[2]["expected_implementation"]=ids["step"]
    apply(c,ws,"stale",wrong,succeeds=False)
    wrong[2]["expected_implementation"]=ids["pairrelease"]
    wrong[0]["canonical_body"]="{ self.pair_value = -1i64; }"
    reject(c,apply(c,ws,"invalid",wrong),"pairrelease")
    ws=c.call("open_workspace",dict(package_name="nested"))
    bad=function(ids,"attempt",FAIL.replace("p.left.amount = p.right.amount","p.left.amount = -1i64")
        .replace("p.right.amount = old","p.left.amount = old"))
    bad[2]["expected_implementation"]=ids["attempt"]
    reject(c,apply(c,ws,"early",bad),"attempt")


def reject(c,ws,key):
    r=c.call("verify_workspace",scope(ws))["report"]
    assert not r["ok"]
    rows=[x for x in r["report"]["state_mutation_checks"] if x["status"]=="REJECTED"]
    assert rows and all(x["implementation_hash"]==ws["identities"][key] for x in rows)
    if key=="attempt":
        assert all(x["exit"]=="early" and x["component_path"]==["left"] for x in rows)
    assert c.call("commit_workspace",scope(ws),succeeds=False)["code"]=="VerificationFailed"


def native(work,built,level,rustc,ids):
    exports=built["exports"]
    uses="".join(f"use llmlang_native::{exports['nested.'+key]} as {key};\n" for key in ("make","relay","attempt"))
    program=uses+f"""
fn main() {{
    use llmlang_native::Record_{ids["part"]} as Part;
    let audit=Part{{amount:13}};
    let peer=Part{{amount:19}};
    let p=make();
    let live=relay(&audit,&peer,p);
    assert_eq!((live.left.amount,live.right.amount,live.pair_value),(2,3,5));
    assert_eq!((audit.amount,peer.amount),(13,19));
    // TRANSFER
    assert!(matches!(attempt(live,true),Err(23)));
    // ERROR
    let returned=attempt(relay(&audit,&peer,make()),false).unwrap();
    assert_eq!((returned.left.amount,returned.right.amount),(3,2));
    // TRANSFER
    drop(returned);
    // ERROR
}}"""
    run_native_witness(work,built,level,"transfer",program)
    run_native_witness(work,built,level,"reuse",program.replace("// TRANSFER","drop(p);",1),
                       expected_error="use of moved value")
    instrument=traced(work,level,rustc,{"pair":ids["pairrelease"]},ids["make"])
    trace=program.replace("// TRANSFER",'assert_eq!(llmlang_native::events(),vec![("start",0,0)]);')
    trace=trace.replace("// ERROR",'assert_eq!(llmlang_native::events(),vec![("pair",5,9)]);')
    run_native_witness(work,instrument,level,"observed",trace)


def false_promises(binary,work,store):
    for label,operand in [("sibling","origin.right.amount"),("shared","audit.amount"),
                          ("overflow","origin.pair_value + 1")]:
        with session(binary,work/label,store) as c:
            ws,ids=author(c,PROMISE.replace("origin.left.amount",operand))
            r=c.call("verify_workspace",scope(ws))["report"]
            failed=[x for x in r["report"]["record_result_checks"] if x["status"]=="REJECTED"]
            assert not r["ok"] and {x["implementation_hash"] for x in failed}==({ids["step"],ids["relay"]} if label=="overflow" else {ids["step"]})
            assert {x["kind"] for x in failed}=={"body_conformance","public_refinement","call_refinement"}
            assert all(x["status"]=="VERIFIED" for k in ("state_mutation_checks","state_construction_checks")
                       for x in r["report"][k])
            if label=="overflow":
                assert all(x["arguments"]["origin.pair_value"]==2**63-1 for x in failed)
            print(label,failed[0]["arguments"],flush=True)
            assert c.call("commit_workspace",scope(ws),succeeds=False)["code"]=="VerificationFailed"


def refuse_import(c, ids, pub):
    # Matching logical identity, layout and public mapping do not carry
    # the selected release across a native package boundary.
    client = create(c,"nestedclient")
    retained = [o for o in definitions(PROMISE) if o["op"]!="bind_structure"]
    pin = dict(op="put_import",type="native_package",library="nested",version=pub["version_hash"])
    requirement = dict(function(ids,"step",MOVE)[1],public_contract=local("mapping"))
    error = apply(c,client,"retain",retained+[pin,requirement],succeeds=False)
    assert error["code"]=="ValidationFailed" and error["message"]==(
        "cannot retain nested.Pair for a record call without imported cleanup evidence"
    ), error


def run(binary,work,store):
    false_promises(binary,work,store)
    with session(binary,work/"author",store) as c:
        ws,ids=author(c)
        before=verify(c,ws,ids)
        first=publish(c,ws)
        ws=c.call("open_workspace",dict(package_name="nested"))
        negative(c,ws,ids)
        ws=c.call("open_workspace",dict(package_name="nested"))
        replacement=reset("pair",ids,9)
        replacement[2]["expected_implementation"]=ids["pairrelease"]
        edit=apply(c,ws,"replace",replacement)
        old=ids["pairrelease"]
        ids["pairrelease"]=edit["identities"]["pairrelease"]
        assert old!=ids["pairrelease"]
        after=verify(c,edit,ids)
        assert not {x["context_hash"] for x in before}&{x["context_hash"] for x in after}
        pub=publish(c,edit)
        assert pub["version_hash"]!=first["version_hash"]
        print(first["version_hash"],pub["version_hash"],old,ids["pairrelease"],ids["step"],ids["relay"],flush=True)
        path=clean_git_package(work/"git",pub)
    rustc=os.environ.get("RUSTC","rustc")
    with patch.dict(os.environ,{"RUSTC":capture_compiler(work,rustc)}),session(binary,work/"cold",store) as c:
        assert c.call("import_package",dict(path=str(path)))["version_hash"]==pub["version_hash"]
        ws=c.call("open_workspace",dict(package_name="nested"))
        assert verify(c,ws,ids)==after
        refuse_import(c,ids,pub)
        rows=c.call("inspect_spg",dict(package_name="nested",mode="raw"))["tables"]["functions"]
        for key in ("relay","step"):
            row=rows[ids[key]]
            assert row["bodyHash"]==digest("llmlang-semantic-ast/v1",row["semanticBody"])
            assert ids[key]==digest("llmlang-implementation/v2",dict(
                function_signature_hash=row["functionSignatureHash"],body_hash=row["bodyHash"],
                provided_contract_hash=ids["mapping"],**TARGET))
            ws=apply(c,ws,"again"+key,function(ids,key,row["canonicalBody"],key=="relay")[:1])
            assert ws["identities"][key]==ids[key]
        for x in after:
            assert x["transfer_release"]["selected"]["function_signature_hash"]==rows[ids["pairrelease"]]["functionSignatureHash"]
        for level in (0,3):
            args=dict(package_name="nested",target="linux-x86_64",optimize=bool(level))
            built=c.call("build_package",args)
            assert built["verification_status"]=="unchecked"
            stale=built["build_inputs"]
            next(b for b in stale["bindings"] if b["impl_hash"]==ids["pairrelease"])["impl_hash"]=old
            err=c.call("build_package",dict(args,expected_build_inputs=stale),succeeds=False)
            assert err["code"]=="MissingDependency"
            native(work,built,level,rustc,ids)
    print(store,"passed",flush=True)


if __name__=="__main__":
    with TemporaryDirectory() as root:
        for store in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(),Path(root)/store,store)
