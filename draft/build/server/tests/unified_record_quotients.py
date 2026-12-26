"""Exact record division, conversion and payload projection through ordinary MCP."""
from copy import deepcopy
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from unified_record_expressions import declarations, enumeration, MAKE_STATE
from unified_pod_paths import (CLEAN, KINDS, TARGET, apply, capture_compiler, clean_git_package,
    create, digest, ops, replay, reset, run_native_witness, scope, session)

ENUM = "constant::nested::Sample::"
PLACE = "p.base.first.sample"
MAKE = MAKE_STATE.replace(
    "echo: constant::nested::Status::Idle",
    f"echo: constant::nested::Status::Idle, sample: {ENUM}Data(-17i16, 45u8, true)").replace(
    "code: -2147483648i32", "code: -17i32")
SELECT = f"match {PLACE} {{ {ENUM}Data(x, n, good) => x, {ENUM}Empty => 0i16 }}"
COUNT = SELECT.replace("=> x", "=> n").replace("0i16","0u8")
FLAG = SELECT.replace("=> x", "=> good").replace("0i16","false")
UPDATE = f"""{{
    let old = {SELECT};
    {PLACE} = {ENUM}Data(39i16, 24u8, false);
    p.base.first.part_value = {COUNT};
    if stop {{ return old % 5i16; }}
    {PLACE} = {ENUM}Empty;
    return old / 5i16;
}}"""
FORMS = {
    "update": ("exclusive","I16",UPDATE),
    "finish": ("owned","result",UPDATE.replace("return old % 5i16;", "return Err(17i32);")
               .replace("return old / 5i16;", "Ok(p)")),
    "readout": ("shared","I16","{ return "+SELECT+"; }"),
    "valid": ("shared","Bool","{ return "+FLAG+"; }"),
    "signed": ("shared","I32","{ return p.tail.code / -5i32; }"),
    "remain": ("shared","I32","{ return p.tail.code % -5i32; }"),
    "ratio": ("shared","U16","{ return 65535u16 / p.tail.last_value; }"),
    "small": ("exclusive","U8","""{
        let trunc: U8 = (-17i16 / 5i16) + 3i16;
        let rem: U8 = -2i16 - (-17i16 % 5i16);
        let scaled: U8 = p.tail.last_value % 101u16;
        p.base.first.part_value = scaled + trunc + rem;
        return (p.base.first.part_value as U32 / 3u32) as U8;
    }"""),
    "word_digit": ("shared","U8","{ return (p.limit % (7u8 as UWord)) as U8; }"),
    "word": ("shared","UWord","{ return p.limit % (7u64 as UWord); }"),
}


def sample(key):
    return dict(op="put_enum",id=key,name="nested."+key,copy_policy="copyable",
                variants=[dict(name="Data",payload=["I16","U8","Bool"]),dict(name="Empty",payload=[])])


def exercise(server,work):
    with session(server,work/"author") as c:
        enums = apply(c,create(c,"nested"),"types",[enumeration("Status"),enumeration("Other"),
                    sample("Sample"),sample("Alternate")])
        ids = enums["identities"]
        assert ids["Sample"] != ids["Alternate"]
        rows = declarations(ids)
        part = next(r for r in rows if r.get("id") == "part")
        part["fields"].append(dict(name="sample",type={"constant_hash":ids["Sample"]}))
        base = apply(c,enums,"layout",rows)
        ids.update(base["identities"])
        drops = []
        for key,value in CLEAN.items():
            entries = reset(key,ids,10)
            entries[0]["canonical_body"] = entries[0]["canonical_body"].replace("10i64",value)
            if key == "part":
                entries[0]["canonical_body"] = "{ self.part_value = self.part_value % 1u8 + 11u8; }"
            drops.extend(entries)
        w = apply(c,base,"release",drops)
        releases = {k:w["identities"][k+"release"] for k in KINDS}
        forms = dict(make=("factory","owner",MAKE),**FORMS)
        for key,form in forms.items():
            print(key)
            w = apply(c,w,key,ops(ids,key,*form))
            ids.update(w["identities"])
        report = c.call("verify_workspace",scope(w))["report"]
        assert report["ok"],str([r for r in report["report"]["state_mutation_checks"]
                                 if r["status"] != "VERIFIED"])[:650]
        checks = report["report"]["state_mutation_checks"]
        assert checks and all(r["status"] == "VERIFIED" for r in checks)
        for key in FORMS:
            selected = [r for r in checks if r["implementation_hash"] == ids[key]]
            assert selected
            for r in selected:
                assert ids["Sample"] in r["record_enums"] and ids["Alternate"] not in r["record_enums"]
                assert r["record_words"]["word_bits"] == 64
                if key == "update":
                    assert r["checked_expressions"][-1]["op"] == ("rem" if r["exit"] == "early" else "div")
                if key == "finish":
                    assert r["owner_exit"] == ("destroy" if r["exit"] == "early" else "transfer")
        warm = c.call("verify_workspace",scope(w))["report"]["report"]
        assert warm["state_mutation_checks"] == checks and warm["reused_state_checks"] >= len(checks)
        print(len(checks),"mutation checks",len(warm["state_construction_checks"]),"construction checks",
              warm["reused_state_checks"],"reused state checks")
        pub = c.call("commit_workspace",scope(w))
        print("published",pub["version_hash"])
        rows = c.call("inspect_spg",dict(package_name="nested",mode="raw"))["tables"]["functions"]
        reapply = []
        for key,(mode,result,_) in forms.items():
            row = rows[ids[key]]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
            assert ids[key] == digest("llmlang-implementation/v2",dict(
                function_signature_hash=row["functionSignatureHash"],body_hash=row["bodyHash"],
                provided_contract_hash=ids["plain"],**TARGET))
            if key in ("make","update","finish","valid","readout"):
                assert "Constant_"+ids["Sample"] in row["canonicalBody"]
            reapply.extend(ops(ids,key,mode,result,row["canonicalBody"])[:1])
        ws = c.call("open_workspace",dict(package_name="nested"))
        edited = apply(c,ws,"replay",reapply)
        assert all(edited["identities"][key] == ids[key] for key in forms)
        assert c.call("commit_workspace",scope(edited))["version_hash"] == pub["version_hash"]
        checkout = clean_git_package(work/"git",pub)
    execute(server,work,checkout,pub,ids,releases,rows)
    with session(server,work/"refusals") as c:
        c.call("import_package",{"path":str(checkout)})
        controls(c,ids,releases)


def execute(server,work,checkout,pub,ids,releases,rows):
    rustc = os.environ.get("RUSTC","rustc")
    for backend in ("file","sqlite"):
        with patch.dict(os.environ,{"RUSTC":capture_compiler(work,rustc)}),session(server,work/backend,backend) as c:
            assert c.call("import_package",{"path":str(checkout)})["version_hash"] == pub["version_hash"]
            assert c.call("inspect_spg",dict(package_name="nested",mode="raw"))["tables"]["functions"] == rows
            ws = c.call("open_workspace",dict(package_name="nested"))
            assert c.call("verify_workspace",scope(ws))["report"]["ok"]
            for level in (0,3):
                args = dict(package_name="nested",target="linux-x86_64",optimize=bool(level),
                            expected_version_hash=pub["version_hash"])
                built = c.call("build_package",args)
                receipt = built["build_inputs"]["word_receipts"][ids["word"]]
                assert receipt["record_layouts"][ids["part"]] == ids["partlayout"]
                if level == 0:
                    stale = deepcopy(built["build_inputs"])
                    stale["word_receipts"][ids["word"]]["unsigned"]["word_bits"] = 32
                    assert c.call("build_package",dict(args,expected_build_inputs=stale),
                                  succeeds=False)["code"] == "MissingDependency"
                uses = "".join(f"use llmlang_native::{built['exports']['nested.'+key]} as {key};\n"
                               for key in ["make",*FORMS])
                for tracing in (False,True):
                    events = """assert_eq!(llmlang_native::events(),vec![
                        ("whole",4294967296,14),("branch",1,1),("part",24,11),("last",65535,13)]);""" if tracing else ""
                    src = uses + f"""
fn main() {{
    let mut p = make();
    assert_eq!(core::mem::size_of_val(&p.base.first.sample),8);
    assert_eq!(core::mem::align_of_val(&p.base.first.sample),4);
    assert_eq!(readout(&p),-17);
    assert!(valid(&p));
    for x in [i32::MIN,-17,-5,-1,0,1,5,17,i32::MAX] {{
        p.tail.code = x;
        assert_eq!(signed(&p),x / -5);
        assert_eq!(remain(&p),x % -5);
    }}
    assert_eq!(ratio(&p),1);
    assert_eq!(word(&p),u64::MAX % 7);
    assert_eq!(word_digit(&p),(u64::MAX % 7) as u8);
    assert_eq!(small(&mut p), ((65535u16 % 101)/3) as u8);
    assert_eq!(update(&mut p,true),-2);
    assert_eq!(readout(&p),39);
    assert!(!valid(&p));
    drop(p);
    {events}
    let mut q = make();
    assert_eq!(update(&mut q,false),-3);
    assert_eq!(readout(&q),0);
    drop(q);
    {events}
    assert!(matches!(finish(make(),true),Err(17)));
    {events}
    drop(finish(make(),false).unwrap());
    {events}
}}
"""
                    target = replay(work,level,rustc,releases) if tracing else built
                    run_native_witness(work,target,level,"quotient"+str(tracing),src)
            print(backend,pub["version_hash"],"O0/O3 and traces")


def controls(c,ids,releases):
    def opened():
        return c.call("open_workspace",dict(package_name="nested"))
    ws = opened()
    bad = [
        ("factory","owner",MAKE.replace("45u8","45i8")),
        ("factory","owner",MAKE.replace("45u8, true","45u8")),
        ("factory","owner",MAKE.replace("Sample::Data","Alternate::Data")),
        ("exclusive","I16",UPDATE.replace("Sample::Data(39","Sample::Absent(39")),
        ("exclusive","I16",UPDATE.replace("24u8","24u16")),
        ("shared","I16","{ return "+SELECT.replace(", "+ENUM+"Empty => 0i16","")+"; }"),
        ("shared","I16","{ return "+SELECT.replace("Data(x, n, good)","Data(x, n)")+"; }"),
        ("shared","I16","{ return "+SELECT.replace("=> x","=> n")+"; }"),
        ("shared","I16","{ return "+SELECT.replace("=> x","=> missing")+"; }"),
        ("shared","I16","{ return "+SELECT.replace("Sample::Empty","Alternate::Empty")+"; }"),
        ("shared","I16","{ return "+SELECT.replace("Sample::Empty","Sample::Data(y,z,t)")+"; }"),
        ("shared","I16",UPDATE),
        ("exclusive","I16",UPDATE.replace("let old","let stolen = p.base; let old")),
        ("shared","I32","{ return p.tail.code / 3u32; }"),
        ("shared","I32","{ return p.base.branch_value as I32; }"),
        ("shared","U64","{ let n: U64 = p.limit; return n; }"),
        ("shared","U8","{ let n: U8 = narrow_u8(p.tail.count, disable); return n; }"),
        ("shared","U8","{ let n: U8 = narrow_u8(p.tail.count, runtime); return n; }"),
    ]
    for i,form in enumerate(bad):
        err = apply(c,ws,"invalid"+str(i),ops(ids,"bad",*form)[:1],succeeds=False)
        assert err["code"] == "ValidationFailed",(i,err)
    print(len(bad),"source refusals")
    # A forbidden payload declaration cannot be nested in a copyable owner.
    forbidden = dict(sample("Linear"),copy_policy="forbidden")
    err = apply(c,ws,"linear",[forbidden,dict(op="put_structure",id="bad",name="nested.Bad",
        parents=[],fields=[dict(name="value",type={"constant_hash":{"local":"Linear"}})],
        copy_policy="copyable")],succeeds=False)
    assert "copy" in err["message"],err
    print("non-Copy owner refusal")
    cases = [
        ("signed","{ return p.tail.code / -1i32; }","div"),
        ("remain","{ return p.tail.code % -1i32; }","rem"),
        ("signed","{ return p.tail.code / p.tail.code; }","div"),
        ("word","{ return p.limit % p.limit; }","rem"),
        ("update",UPDATE.replace("old % 5i16","old % -1i16"),"rem"),
        ("update",UPDATE.replace("old / 5i16","old / -1i16"),"div"),
        ("small",FORMS["small"][2].replace(" % 101u16",""),"convert"),
        ("signed","{ return (p.tail.code as I8) as I32; }","convert"),
        ("update",UPDATE.replace("24u8","101u8"),"invariant"),
        ("cleanup","{ self.part_value = self.part_value % self.part_value; }","rem"),
        ("word_digit","{ return p.limit as U8; }","convert"),
    ]
    for i,(key,body,op) in enumerate(cases):
        if key == "cleanup":
            edit = reset("part",ids,10)
            edit[0]["canonical_body"] = body
            edit[2]["expected_implementation"] = releases["part"]
        else:
            edit = ops(ids,key,*FORMS[key][:2],body)
            edit[2]["expected_implementation"] = ids[key]
        staged = apply(c,opened(),"case"+str(i),edit)
        result = c.call("verify_workspace",scope(staged))["report"]
        assert not result["ok"],(i,key)
        failed = [r for r in result["report"]["state_mutation_checks"] if r["status"] == "REJECTED"]
        pin = staged["identities"][edit[0]["id"]]
        assert failed and all(r["implementation_hash"] == pin for r in failed),(i,key)
        row = failed[0]
        if op == "invariant":
            assert row["after"]["base.first.part_value"] == 101
        else:
            calc = row["overflow" if op == "convert" else "invalid_division"]
            assert calc["op"] == op and row["in_range"][str(calc["temp"])] is False
        if i in (0,1,2):
            assert row["before"]["tail.code"] == (0 if i == 2 else -(2**31))
        if i in (4,5):
            assert {r["exit"] for r in failed} == ({"early"} if i == 4 else {"normal"})
            assert row["before"]["base.first.sample#tag"] == 0
            assert row["before"]["base.first.sample#0_0"] == -32768
        assert c.call("commit_workspace",scope(staged),succeeds=False)["code"] == "VerificationFailed"
        print("counterexample",i,key,op)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(),Path(tmp))
