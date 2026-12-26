"""Qualified arithmetic and ADR-066 nominal unit fields through ordinary MCP."""
from copy import deepcopy
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from unified_pod_paths import (CLEAN, KINDS, MAKE, TARGET, apply, capture_compiler,
    clean_git_package, create, digest, field, layout, ops, replay, reset,
    run_native_witness, scope, session)

STATUS = "constant::nested::Status::"
MAKE_STATE = MAKE.replace("delta: -128i8", f"delta: -128i8, state: {STATUS}Idle, echo: {STATUS}Idle").replace(
    "255u8", "80u8").replace("bits: ", "other_state: constant::nested::Other::Idle, bits: ")
UPDATE = """{
    let old = p.base.first.part_value;
    let prior = p.base.first.state;
    p.base.first.part_value = (old * 2u8) - old;
    p.base.first.state = constant::nested::Status::Busy;
    p.base.first.echo = p.base.first.state;
    if stop { return old + 1u8; }
    p.base.first.state = prior;
    p.base.first.echo = prior;
    return old * 2u8;
}"""
FORMS = {
    "update": ("exclusive", "U8", UPDATE),
    "calculate": ("shared", "U8", "{ return (p.base.first.part_value + 2u8) * 2u8; }"),
    "words": ("exclusive", "UWord", """{
        let before = p.whole_value as I64;
        p.whole_value = (before - 1i64 + 1i64) as IWord;
        p.limit = p.bits as UWord;
        return p.limit - p.limit;
    }"""),
    "finish": ("owned", "result", UPDATE.replace("return old + 1u8;", "return Err(23i32);")
               .replace("return old * 2u8;", "Ok(p)")),
    "signed": ("shared","I32","{ return p.tail.code - p.tail.code; }"),
}


def enumeration(key, policy="copyable"):
    return dict(op="put_enum", id=key, name="nested."+key, copy_policy=policy,
                variants=[dict(name=name, payload=[]) for name in ("Idle","Busy")])


def declarations(pins):
    rows = layout()
    def get(key):
        return next(r for r in rows if r.get("id") == key)
    status = {"constant_hash":pins["Status"]}
    part = get("partrules")
    part["rules"][0]["predicate"]["right"]["value"] = 100
    for member in ("state","echo"):
        part["state_signature"]["roles"][0]["shape"]["fields"].append(dict(path=[member],type=status))
        get("part")["fields"].append(dict(name=member,type=status))
    part["rules"].append(dict(kind="invariant",check_boundary="operation_exit",
        predicate=dict(op="binary",operator="eq",left=field("state"),right=field("echo"))))
    get("whole")["fields"].insert(-1,dict(name="other_state",type={"constant_hash":pins["Other"]}))
    return rows


def exercise(server,work):
    with session(server,work/"author") as c:
        enums = apply(c,create(c,"nested"),"types",[enumeration("Status"),enumeration("Other")])
        ids = enums["identities"]
        assert ids["Status"] != ids["Other"]
        for key in ("Status","Other"):
            row = enumeration(key)
            assert ids[key] == digest("llmlang-constant/v1",[row["name"],dict(kind="enum",
                copy_policy="copyable",variants=row["variants"])])
        base = apply(c,enums,"layout",declarations(ids))
        ids.update(base["identities"])
        drops = []
        for key,value in CLEAN.items():
            entries = reset(key,ids,10)
            entries[0]["canonical_body"] = entries[0]["canonical_body"].replace("10i64",value)
            if key == "part":
                entries[0]["canonical_body"] = "{ self.part_value = self.part_value - self.part_value + 11u8; }"
            drops.extend(entries)
        released = apply(c,base,"release",drops)
        releases = {k:released["identities"][k+"release"] for k in KINDS}
        forms = dict(make=("factory","owner",MAKE_STATE),**FORMS)
        w = released
        for key,form in forms.items():
            print(key)
            w = apply(c,w,key,ops(ids,key,*form))
            ids.update(w["identities"])
        report = c.call("verify_workspace",scope(w))["report"]
        assert report["ok"],str(report)[:500]
        checks = report["report"]["state_mutation_checks"]
        assert all(r["status"] == "VERIFIED" for r in checks)
        for key in FORMS:
            rows = [r for r in checks if r["implementation_hash"] == ids[key]]
            assert rows
            for r in rows:
                assert set(r["record_enums"]) == {ids["Status"],ids["Other"]}
                assert r["record_words"]["word_bits"] == 64
                assert r["checked_expressions"]
                if key == "update":
                    assert r["checked_expressions"][-1]["op"] == ("add" if r["exit"] == "early" else "mul")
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
            if key in ("make","update","finish"):
                assert "Constant_"+ids["Status"] in row["canonicalBody"]
            reapply.extend(ops(ids,key,mode,result,row["canonicalBody"])[:1])
        ws = c.call("open_workspace",dict(package_name="nested"))
        edited = apply(c,ws,"replay",reapply)
        assert all(edited["identities"][key] == ids[key] for key in forms)
        assert c.call("commit_workspace",scope(edited))["version_hash"] == pub["version_hash"]
        checkout = clean_git_package(work/"git",pub)
        controls(c,ids,releases)
    execute(server,work,checkout,pub,ids,releases,rows)


def controls(c,ids,releases):
    def opened():
        return c.call("open_workspace",dict(package_name="nested"))
    bad = [
        ("factory","owner",MAKE_STATE.replace("Status::Idle","Status::Bad")),
        ("factory","owner",MAKE_STATE.replace("Status::Idle","Other::Idle")),
        ("exclusive","U8",UPDATE.replace("Status::Busy","Status::Missing")),
        ("exclusive","U8",UPDATE.replace(STATUS+"Busy","p.other_state")),
        ("exclusive","U8",UPDATE.replace(STATUS+"Busy","0u32")),
        ("exclusive","U8",UPDATE.replace("old * 2u8","old * 2u16")),
        ("exclusive","U8",UPDATE.replace("old * 2u8","prior + prior")),
        ("exclusive","U8",UPDATE.replace("p.base.first.state","p.base.state")),
        ("shared","U8",UPDATE),
        ("exclusive","UWord",FORMS["words"][2].replace("p.bits as UWord","p.bits")),
        ("exclusive","UWord",FORMS["words"][2].replace("p.bits as UWord","before as UWord")),
    ]
    ws = opened()
    for i,form in enumerate(bad):
        err = apply(c,ws,"invalid"+str(i),ops(ids,"bad",*form)[:1],succeeds=False)
        assert err["code"] == "ValidationFailed",(i,err)
    print(len(bad),"invalid source refusals")
    for i in range(4):
        rule = next(row for row in declarations(ids) if row.get("id") == "partrules")
        views = rule["state_signature"]["roles"][0]["shape"]["fields"]
        edit = []
        if i == 0:
            views[-1]["type"] = {"constant_hash":ids["Other"]}
        elif i == 1:
            rule["rules"][-1]["predicate"]["operator"] = "lt"
        else:
            extra = enumeration("Unique", "forbidden" if i == 2 else "copyable")
            if i == 3:
                extra["variants"][0]["payload"] = ["U8"]
            edit.append(extra)
            for view in views[-2:]:
                view["type"] = {"constant_hash":{"local":"Unique"}}
        err = apply(c,ws,"invalidview"+str(i),[*edit,rule],succeeds=False)
        assert err["code"] == "ValidationFailed",(i,err)
    print("4 invalid enum view refusals")
    cases = [
        ("update", UPDATE.replace("old * 2u8","old * 3u8"),{"normal","early"}),
        ("update", UPDATE.replace("old + 1u8","old + 200u8"),{"early"}),
        ("update", UPDATE.replace("old * 2u8;","old * 3u8;"),{"normal"}),
        ("update", UPDATE.replace("p.base.first.echo = p.base.first.state;",""),{"early"}),
        ("update", UPDATE.replace("p.base.first.state = prior;",""),{"normal"}),
        ("words", FORMS["words"][2].replace("p.limit - p.limit","p.limit + (1u64 as UWord)"),None),
        ("words", FORMS["words"][2].replace("before - 1i64 + 1i64","before + 1i64 - 1i64"),None),
        ("signed","{ return p.tail.code - 1i32; }",None),
        ("cleanup","{ self.part_value = self.part_value + 200u8; }",None),
        ("cleanup","{ self.state = constant::nested::Status::Busy; }",None),
        ("make",MAKE_STATE.replace("echo: "+STATUS+"Idle","echo: "+STATUS+"Busy"),None),
        ("words", FORMS["words"][2].replace("p.bits as UWord","(p.bits * p.bits) as UWord"),None),
    ]
    for i,(key,body,exits) in enumerate(cases):
        if key == "cleanup":
            edit = reset("part",ids,10)
            edit[0]["canonical_body"] = body
            edit[2]["expected_implementation"] = releases["part"]
        else:
            mode,result = ("factory","owner") if key == "make" else FORMS[key][:2]
            edit = ops(ids,key,mode,result,body)
            edit[2]["expected_implementation"] = ids[key]
        staged = apply(c,opened(),"counter"+str(i),edit)
        result = c.call("verify_workspace",scope(staged))["report"]
        assert not result["ok"],(i,key)
        section = "state_construction_checks" if key == "make" else "state_mutation_checks"
        failed = [r for r in result["report"][section] if r["status"] == "REJECTED"]
        pin = staged["identities"][edit[0]["id"]]
        assert failed and all(r["implementation_hash"] == pin for r in failed),(i,key)
        if i in (0,1,2,5,6,7,8,11):
            for row in failed:
                assert row["in_range"][str(row["overflow"]["temp"])] is False
                assert "after" not in row
        else:
            assert all("overflow" not in row for row in failed)
        if exits:
            assert {r["exit"] for r in failed} == exits,(i,key)
        assert c.call("commit_workspace",scope(staged),succeeds=False)["code"] == "VerificationFailed"
        print("counterexample",i,key,exits)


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
                receipt = built["build_inputs"]["word_receipts"][ids["words"]]
                assert receipt["record_layouts"][ids["part"]] == ids["partlayout"]
                if level == 0:
                    stale = deepcopy(built["build_inputs"])
                    stale["word_receipts"][ids["words"]]["signed"]["word_bits"] = 32
                    assert c.call("build_package",dict(args,expected_build_inputs=stale),
                                  succeeds=False)["code"] == "MissingDependency"
                uses = "".join(f"use llmlang_native::{built['exports']['nested.'+key]} as {key};\n"
                               for key in ["make",*FORMS])
                for tracing in (False,True):
                    events = """assert_eq!(llmlang_native::events(),vec![
                        ("whole",4294967296,14),("branch",1,1),("part",80,11),("last",65535,13)]);""" if tracing else ""
                    src = uses + f"""
fn main() {{
    let mut p = make();
    assert_eq!(core::mem::size_of_val(&p.base.first.state),4);
    assert_eq!(p.base.first.state as u32,0);
    assert_eq!(calculate(&p),164);
    assert_eq!(signed(&p),0);
    assert_eq!(update(&mut p,true),81);
    assert_eq!((p.base.first.state as u32,p.base.first.echo as u32),(1,1));
    assert_eq!(words(&mut p),0);
    assert_eq!(p.limit,u64::MAX);
    drop(p);
    {events}
    let mut q = make();
    assert_eq!(update(&mut q,false),160);
    assert_eq!((q.base.first.state as u32,q.base.first.echo as u32),(0,0));
    drop(q);
    {events}
    assert!(matches!(finish(make(),true),Err(23)));
    {events}
    drop(finish(make(),false).unwrap());
    {events}
}}
"""
                    target = replay(work,level,rustc,releases) if tracing else built
                    run_native_witness(work,target,level,"expression"+str(tracing),src)
            print(backend,pub["version_hash"],"O0/O3 and traces")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(),Path(tmp))
