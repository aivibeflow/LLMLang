"""Ordinary affine enum field guards, constructor prefixes and cleanup."""
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from unified_record_quotients import (MAKE, ENUM, PLACE, sample, declarations, enumeration,
    CLEAN, KINDS, TARGET, apply, capture_compiler, clean_git_package, create,
    digest, ops, replay, reset, run_native_witness, scope, session)

GUARD = f"""match {PLACE} {{
    {ENUM}Data(x,n,ok) if ok => n,
    {ENUM}Data(a,b,c) => 7u8,
    {ENUM}Empty => 0u8
}}"""
CHANGE = f"""{{
    let old = {GUARD};
    let fresh = {ENUM}Data(3i16, 155u8, false);
    let next = fresh;
    {PLACE} = next;
    p.base.first.part_value = {GUARD};
    if stop {{ return old; }}
    {PLACE} = {ENUM}Data(4i16, 91u8, true);
    p.base.first.part_value = {GUARD};
    return p.base.first.part_value;
}}"""
FINISH = CHANGE.replace("return old;", "return Err(37i32);").replace("return p.base.first.part_value;", "Ok(p)")
BRANCH, REST = MAKE.split("base: ")[1].split(",\n        tail: ")
LAST, REST = REST.split(",\n        whole_value: ")
ATTEMPT = f"""{{
    let parent = {BRANCH};
    let tail = {LAST};
    let ticket = {ENUM}Data(5i16, 1u8, true);
    if fail {{ return Err(42i32); }}
    Ok(Record_WHOLE {{ base: parent, tail: tail, ticket: ticket, whole_value: {REST.split('}')[0]} }})
}}"""
FORMS = {
    "attempt": ("factory","result",ATTEMPT),
    "view": ("shared","U8","{ return "+GUARD+"; }"),
    "change": ("exclusive","U8",CHANGE),
    "consume": ("owned","U8",CHANGE),
    "finish": ("owned","result",FINISH),
}


def entries(ids,key,src):
    mode,result,_ = FORMS[key]
    group = ops(ids,key,mode,result,src)
    if key == "attempt":
        for row in group[:2]:
            row["signature"] = row["signature"].replace("()","(fail: Bool)")
    return group


def renamed_view(ids):
    source = FORMS["view"][2].replace("x,n,ok","u,v,flag").replace("if ok => n","if flag => v")
    return entries(ids,"view",source)[:1]


def exercise(server,work):
    with session(server,work/"author") as c:
        types = [enumeration("Status"),enumeration("Other"),
            dict(sample("Sample"),copy_policy="forbidden"),sample("Alternate")]
        enums = apply(c,create(c,"nested"),"types",types)
        peer = apply(c,create(c,"nested"),"types",types)
        assert peer["workspace_id"] != enums["workspace_id"]
        assert peer["identities"] == enums["identities"]
        ids = enums["identities"]
        layout = declarations(ids)
        for key,name,index in (("part","sample",99),("whole","ticket",1)):
            row = next(r for r in layout if r.get("id") == key)
            row["fields"].insert(index,dict(name=name,type={"constant_hash":ids["Sample"]}))
        base = apply(c,enums,"layout",layout)
        peer = apply(c,peer,"layout",layout)
        assert peer["identities"] == base["identities"]
        ids.update(base["identities"])
        drops = []
        for key,value in CLEAN.items():
            entries_ = reset(key,ids,10)
            entries_[0]["canonical_body"] = entries_[0]["canonical_body"].replace("10i64",value)
            drops.extend(entries_)
        w = apply(c,base,"release",drops)
        peer = apply(c,peer,"release",drops)
        assert peer["identities"] == w["identities"]
        releases = {k:w["identities"][k+"release"] for k in KINDS}
        for key,(_,_,body) in FORMS.items():
            print(key)
            w = apply(c,w,key,entries(ids,key,body))
            ids.update(w["identities"])
        result = c.call("verify_workspace",scope(w))["report"]
        assert result["ok"],str(result)[:1000]
        report = result["report"]
        checks = report["state_mutation_checks"]
        for key in ("view","change","consume","finish"):
            selected = [r for r in checks if r["implementation_hash"] == ids[key]]
            assert selected and all(r["status"] == "VERIFIED" for r in selected)
            for r in selected:
                assert r["record_enums"][ids["Sample"]]["copy_policy"] == "forbidden"
                expected = "borrow" if key in ("view","change") else "destroy"
                if key == "finish" and r["exit"] == "normal":
                    expected = "transfer"
                assert r["owner_exit"] == expected
        made = [r for r in report["state_construction_checks"] if r["implementation_hash"] == ids["attempt"]]
        assert made
        for r in made:
            prefix = r["partial_initialization"]
            assert prefix["initialized"] == ["base","tail","ticket"]
            assert [s["callee_impl_hash"] for s in prefix["cleanup_sequence"]] == [
                releases[k] for k in ("last","branch","part")]
        print(len(checks),"mutation",len(made),"construction")
        pub = c.call("commit_workspace",scope(w))
        # This independent workspace has no local spelling to reuse.
        rejected = apply(c,peer,"rename",renamed_view(ids),succeeds=False)
        assert rejected["message"] == "conflicting immutable implementation", rejected
        rows = c.call("inspect_spg",dict(package_name="nested",mode="raw"))["tables"]["functions"]
        reapply = []
        for key in FORMS:
            row = rows[ids[key]]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
            assert ids[key] == digest("llmlang-implementation/v2",dict(
                function_signature_hash=row["functionSignatureHash"],body_hash=row["bodyHash"],
                provided_contract_hash=ids["plain"],**TARGET))
            assert "Constant_"+ids["Sample"] in row["canonicalBody"]
            reapply.extend(entries(ids,key,row["canonicalBody"])[:1])
        ws = c.call("open_workspace",dict(package_name="nested"))
        edited = apply(c,ws,"replay",reapply)
        assert all(edited["identities"][key] == ids[key] for key in FORMS)
        assert c.call("commit_workspace",scope(edited))["version_hash"] == pub["version_hash"]
        checkout = clean_git_package(work/"git",pub)
        print("published",pub["version_hash"])
    execute(server,work,checkout,pub,rows,releases)
    with session(server,work/"refusals") as c:
        c.call("import_package",{"path":str(checkout)})
        controls(c,ids)


def execute(server,work,checkout,pub,rows,releases):
    rustc = os.environ.get("RUSTC","rustc")
    for backend in ("file","sqlite"):
        with patch.dict(os.environ,{"RUSTC":capture_compiler(work,rustc)}),session(server,work/backend,backend) as c:
            assert c.call("import_package",{"path":str(checkout)})["version_hash"] == pub["version_hash"]
            assert c.call("inspect_spg",dict(package_name="nested",mode="raw"))["tables"]["functions"] == rows
            ws = c.call("open_workspace",dict(package_name="nested"))
            assert c.call("verify_workspace",scope(ws))["report"]["ok"]
            for level in (0,3):
                built = c.call("build_package",dict(package_name="nested",target="linux-x86_64",optimize=bool(level),
                               expected_version_hash=pub["version_hash"]))
                uses = "".join(f"use llmlang_native::{built['exports']['nested.'+key]} as {key};\n" for key in FORMS)
                for tracing in (False,True):
                    def events(n):
                        if not tracing:
                            return ""
                        items = ('("last",65535,13),("branch",1,1),("part",80,11)' if n == "partial" else
                                 '' if n is None else
                                 f'("whole",4294967296,14),("branch",1,1),("part",{n},11),("last",65535,13)')
                        return f"assert_eq!(llmlang_native::events(),vec![{items}]);"
                    src = uses + f"""
fn main() {{
    assert!(matches!(attempt(true),Err(42)));
    {events("partial")}
    let mut p = attempt(false).unwrap();
    assert_eq!(view(&p),45);
    assert_eq!(view(&p),45);
    assert_eq!(change(&mut p,true),45);
    assert_eq!(view(&p),7);
    assert_eq!(p.base.first.part_value,7);
    assert_eq!(change(&mut p,false),91);
    assert_eq!(view(&p),91);
    {events(None)}
    drop(p);
    {events(91)}
    assert_eq!(consume(attempt(false).unwrap(),true),45);
    {events(7)}
    assert_eq!(consume(attempt(false).unwrap(),false),91);
    {events(91)}
    assert!(matches!(finish(attempt(false).unwrap(),true),Err(37)));
    {events(7)}
    let q = finish(attempt(false).unwrap(),false).unwrap();
    assert_eq!(view(&q),91);
    {events(None)}
    drop(q);
    {events(91)}
}}
"""
                    target = replay(work,level,rustc,releases) if tracing else built
                    run_native_witness(work,target,level,"affine"+str(tracing),src)
            print(backend,"O0/O3 and traces")


def controls(c,ids):
    def opened():
        return c.call("open_workspace",dict(package_name="nested"))
    w = opened()
    view = FORMS["view"][2]
    # An imported local row keeps its original names and all proof inputs.
    address = dict(workspace_id=w["workspace_id"],mode="raw")
    before = c.call("inspect_spg",address)["tables"]["functions"]
    alpha = apply(c,w,"rename",renamed_view(ids))
    assert alpha["identities"]["view"] == ids["view"]
    assert c.call("inspect_spg",address)["tables"]["functions"] == before
    assert c.call("verify_workspace",scope(alpha))["report"]["ok"]
    w = opened()
    distinct = apply(c,opened(),"fallback",entries(ids,"view",view.replace("7u8","9u8"))[:1])
    assert distinct["identities"]["view"] != ids["view"]
    bad = [
        ("change",CHANGE.replace(" = next;"," = fresh;")),
        ("change",CHANGE.replace("if stop",f"{PLACE} = next; if stop")),
        ("change",CHANGE.replace("return p.base",f"{PLACE} = next; return p.base")),
        ("change",CHANGE.replace("let old",f"let stolen = {PLACE}; let old")),
        ("change",CHANGE.replace(" = next;"," = p.ticket;")),
        ("consume",CHANGE.replace("let old","let moved = p; let old")),
        ("attempt",ATTEMPT.replace("tail: tail","tail: parent")),
        ("attempt",ATTEMPT.replace("ticket: ticket","ticket: parent")),
        ("attempt",ATTEMPT.replace("Sample::Data(5","Alternate::Data(5")),
        ("view",view.replace("if ok","if n")),
        ("view",view.replace("if ok","if c")),
        ("view",view.replace("Data(a,b,c) =>","Data(a,b,c) if c =>")),
        ("view",view.replace("if ok ","")),
        ("view",view.replace("Sample::Empty","Alternate::Empty")),
        ("view",view.replace("return",f"{PLACE} = {ENUM}Empty; return")),
    ]
    for i,(key,src) in enumerate(bad):
        refusal = apply(c,w,"invalid"+str(i),entries(ids,key,src)[:1],succeeds=False)
        assert refusal["code"] == "ValidationFailed",(i,refusal)
        if i < 3:
            assert "use after enum move" in refusal["message"],refusal
    for i,ty in enumerate(("ByteVec",{"struct_impl_hash":ids["part"]})):
        decl = sample("Owned")
        decl["variants"][0]["payload"] = [ty]
        apply(c,w,"payload"+str(i),[decl],succeeds=False)
    print(len(bad),"invalid sources and two unsupported payload declarations")
    # Keep the entry snapshot through both replacements. The invariant
    # applies on operation exit, after the final write on that path.
    old = CHANGE.replace("part_value = "+GUARD,"part_value = old")
    for i,source in enumerate((
        CHANGE.replace("155u8, false","155u8, true"),
        CHANGE.replace("91u8, true","101u8, true"),
        old,
        old.replace("7u8","101u8").replace("=> n","=> 3u8"),
        CHANGE.replace("if stop","p.base.branch_value = false; if stop"),
    )):
        group = entries(ids,"change",source)
        group[2]["expected_implementation"] = ids["change"]
        edited = apply(c,opened(),"unsafe"+str(i),group)
        result = c.call("verify_workspace",scope(edited))["report"]
        assert not result["ok"]
        failed = [r for r in result["report"]["state_mutation_checks"] if r["status"] == "REJECTED"]
        assert failed and all(r["implementation_hash"] == edited["identities"]["change"] for r in failed)
        assert {r["exit"] for r in failed} == ({0:{"early"},1:{"normal"}}.get(i,{"early","normal"}))
        row = failed[0]
        if i == 4:
            assert row["after"]["base.branch_value"] is False
        else:
            assert row["after"]["base.first.part_value"] > 100
        if i in (2,3):
            assert row["before"]["base.first.sample#tag"] == 0
            assert row["before"]["base.first.sample#0_2"] is (i == 2)
        assert c.call("commit_workspace",scope(edited),succeeds=False)["code"] == "VerificationFailed"
        print("guard counterexample",i)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(),Path(tmp))
