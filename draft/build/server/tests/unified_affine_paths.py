"""Verify qualified affine transfers, snapshots and selected legacy cleanup."""
import os
import sys
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from unified_invariant_constructor import TARGET, apply, create, digest, public_function, run_native_witness, scope, session
from unified_nested_cleanup import attempt, capture_compiler, definitions, factory, reset, traced
from unified_stdlib_byte_sequence_e2e import clean_git_package

PART = "p.base.first.part_value"
LAST = "p.tail.last_value"
SWAP = """{
    let old = p.base.first.part_value;
    p.base.first.part_value = p.tail.last_value;
    if stop { return old; }
    p.tail.last_value = old;
    return p.base.first.part_value;
}"""
RELEASE = """{
    let snapshot = self.base.first.part_value;
    self.base.first.part_value = self.tail.last_value;
    self.whole_value = snapshot;
}"""
FORMS = {
    "restore": ("exclusive","I64","{ let old = p.base.first.part_value; p.base.first.part_value = 0i64; p.base.first.part_value = old; return old; }"),
    "observe": ("shared","I64","{ return p.base.first.part_value; }"),
    "swap": ("exclusive","I64",SWAP),
    "finish": ("owned","I64",SWAP),
    "fallible": ("owned","result",SWAP.replace("return old;", "return Err(23i32);")
                 .replace("return p.base.first.part_value;", "Ok(p)")),
    "transfer": ("owned","owner","{ p.base.first.part_value = p.tail.last_value; return p; }"),
}


def operation(ids, key, mode, result, body):
    record = '{"struct_impl_hash":"' + ids["whole"] + '"}'
    param = record if mode == "owned" else '{"borrow":"' + mode + '","type":' + record + '}'
    flag = ", stop: Bool" if "if stop" in body else ""
    if result == "result":
        result = '{"result":[' + record + ',"I32"]}'
    sig = f'(p: {param}{flag}) -> {record if result == "owner" else result}'
    ops = public_function("nested", key, sig, body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def execute(work, built, level, rustc, providers, start):
    names = list(FORMS) + ["make2"]
    uses = "".join(f"use llmlang_native::{built['exports']['nested.'+key]} as {key};\n" for key in names)
    for instrument in (False,True):
        # Keep the actual artifact test independent of the trace replay.
        artifact = traced(work,level,rustc,providers,start) if instrument else built
        def check(events):
            rows = ",".join(f'("{key}",{before},{after})' for key,before,after in events)
            return f"assert_eq!(llmlang_native::events(),vec![{rows}]);" if instrument else ""
        begin = [("start",0,0)]
        branch = [("branch",2,12)]
        def complete(first, last):
            # Whole.release updates the nested Part before Part.release runs.
            return [("whole",4,first),*branch,("part",last,11),("last",last,13)]
        program = uses + f"""
fn main() {{
    assert!(matches!(make2(true),Err(11)));
    {check(begin+[("last",3,13),*branch,("part",1,11)])}
    let mut p = make2(false).unwrap();
    assert_eq!(observe(&p),1);
    assert_eq!(swap(&mut p,false),3);
    assert_eq!((observe(&p),p.tail.last_value),(3,1));
    assert_eq!(restore(&mut p),3);
    let moved = transfer(p);
    assert_eq!((observe(&moved),moved.tail.last_value),(1,1));
    {check(begin)}
    drop(moved);
    {check(complete(1,1))}
    assert!(matches!(fallible(make2(false).unwrap(),true),Err(23)));
    {check(begin+complete(3,3))}
    let returned = fallible(make2(false).unwrap(),false).unwrap();
    assert_eq!((observe(&returned),returned.tail.last_value),(3,1));
    {check(begin)}
    drop(returned);
    {check(complete(3,1))}
    assert_eq!(finish(make2(false).unwrap(),true),1);
    {check(begin+complete(3,3))}
    assert_eq!(finish(make2(false).unwrap(),false),3);
    {check(begin+complete(3,1))}
}}
"""
        run_native_witness(work,artifact,level,"affine"+str(instrument),program)


def controls(c, w, ids, providers):
    invalid = [
        ("exclusive",SWAP.replace(PART,"p.part_value")),
        ("exclusive",SWAP.replace(LAST,"p.base.missing.last_value")),
        ("shared",SWAP),
        ("owned",SWAP.replace("let old = "+PART,"let old = p.base.first")),
        ("owned",SWAP.replace("let old =","let alias = p; let old =")),
        ("owned",SWAP.replace("let old =","core::mem::forget(p); let old =")),
        ("owned",SWAP.replace("let old =","drop(p.tail); let old =")),
        ("exclusive",SWAP.replace("return old","return p")),
    ]
    for i,(mode,body) in enumerate(invalid):
        err = apply(c,w,"invalid"+str(i),operation(ids,"bad",mode,"I64",body),succeeds=False)
        assert err["code"] == "ValidationFailed", err
    # Swap constructor member names but keep the exact component values.
    wrong = attempt(ids,2)
    wrong[0]["canonical_body"] = wrong[0]["canonical_body"].replace(
        "base: early, tail: late","tail: late, base: early")
    err = apply(c,w,"order",wrong[:1],succeeds=False)
    assert err["code"] == "ValidationFailed", err
    off_target = operation(ids,"other",*FORMS["finish"])[0]
    off_target.update(arch="aarch64",os="linux")
    err = apply(c,w,"wrongAbi",[off_target],succeeds=False)
    assert err["code"] == "ValidationFailed",err
    print(len(invalid)+2,"authoring refusals")
    bad = [
        ("early", FORMS["fallible"][2].replace(PART+" = "+LAST,PART+" = 0i64")
         .replace(LAST+" = old", PART+" = old")),
        ("normal",SWAP.replace(LAST+" = old",LAST+" = 0i64")),
        ("cleanup",RELEASE.replace("self.whole_value = snapshot","self.whole_value = 0i64")),
    ]
    for exit_name,body in bad:
        if exit_name == "cleanup":
            ops = reset("whole",ids,14)
            ops[0]["canonical_body"] = body
            ops[2]["expected_implementation"] = providers["whole"]
        else:
            key = "fallible" if exit_name == "early" else "finish"
            ops = operation(ids,key,"owned",FORMS[key][1],body)
            ops[2]["expected_implementation"] = ids[key]
        edit = apply(c,c.call("open_workspace",{"package_name":"nested"}),"wrong"+exit_name,ops)
        report = c.call("verify_workspace",scope(edit))
        assert not report["report"]["ok"]
        checks = report["report"]["report"]["state_mutation_checks"]
        failed = [r for r in checks if r["status"] == "REJECTED"]
        assert failed and all(r["implementation_hash"] == edit["identities"][ops[0]["id"]] for r in failed)
        if exit_name != "cleanup":
            assert {r["exit"] for r in failed} == {exit_name}
        key = {"early":PART[2:],"normal":LAST[2:],"cleanup":"whole_value"}[exit_name]
        assert all(r["component_path"] == key.split(".")[:-1] for r in failed)
        assert all(int(r["before"][key]) > 0 and int(r["after"][key]) == 0 for r in failed)
        print(exit_name,key,"zero violates the invariant")
        assert c.call("commit_workspace",scope(edit),succeeds=False)["code"] == "VerificationFailed"


def strict_boundary(server, work):
    # A transient zero is repairable only at operation_exit. A write rule
    # must reject that exact same source at the first assignment.
    rows = definitions()
    part, = [row for row in rows if row.get("id") == "partrules"]
    part["rules"][0]["check_boundary"] = "write"
    with session(server,work/"strict") as c:
        base = apply(c,create(c,"nested"),"strict",rows)
        ids = base["identities"]
        drops = [op for key in ("part","branch","last","whole") for op in reset(key,ids,10)]
        ready = apply(c,base,"drops",drops)
        edit = apply(c,ready,"restore",operation(ids,"restore",*FORMS["restore"]))
        result = c.call("verify_workspace",scope(edit))
        assert not result["report"]["ok"]
        checks = result["report"]["report"]["state_mutation_checks"]
        failed, = [r for r in checks if r["status"] == "REJECTED"]
        assert failed["implementation_hash"] == edit["identities"]["restore"]
        assert failed["component_path"] == ["base","first"] and failed["step"] == 1
        assert failed["check_boundary"] == "write" and int(failed["after"][PART[2:]]) == 0
        assert c.call("commit_workspace",scope(edit),succeeds=False)["code"] == "VerificationFailed"
        print("write invariant rejected transient zero")


def exercise(server, work):
    strict_boundary(server,work)
    keys = ["whole","branch","part","last"]
    with session(server,work/"author") as c:
        base = apply(c,create(c,"nested"),"base",definitions())
        ids = base["identities"]
        drops = []
        for key, value in [("part",11),("branch",12),("last",13),("whole",14)]:
            ops = reset(key,ids,value)
            if key == "whole":
                ops[0]["canonical_body"] = RELEASE
            drops.extend(ops)
        released = apply(c,base,"release",drops)
        providers = {k:released["identities"][k+"release"] for k in keys}
        made = apply(c,released,"factory",factory(ids))
        start = made["identities"]["start"]
        w = apply(c,made,"construct",attempt(ids,2))
        ids.update(w["identities"])
        for key, form in FORMS.items():
            w = apply(c,w,key,operation(ids,key,*form))
            ids.update(w["identities"])
        result = c.call("verify_workspace",scope(w))
        report = result["report"]["report"]
        assert result["report"]["ok"], str(report)[:450]
        checks = report["state_mutation_checks"]
        assert len(checks) == 37 and all(r["status"] == "VERIFIED" for r in checks)
        constructed = [r for r in report["state_construction_checks"] if r["implementation_hash"] == ids["make2"]]
        assert len(constructed) == 4
        for r in constructed:
            assert r["status"] == "VERIFIED"
            assert [v["callee_impl_hash"] for v in r["cleanup_sequence"]] == [providers[k] for k in keys]
            assert [v["callee_impl_hash"] for v in r["partial_initialization"]["cleanup_sequence"]] == [
                providers[k] for k in ("last","branch","part")]
        for key in FORMS:
            rows = [r for r in checks if r["implementation_hash"] == ids[key]]
            assert rows and all(r["status"] == "VERIFIED" for r in rows), key
            if key in ("swap","finish","fallible"):
                assert {r["exit"] for r in rows} == {"early","normal"}
            for r in rows:
                assert r["root_type_hash"] == ids["wholetype"]
                assert r["root_layout_hash"] == ids["wholelayout"]
                assert [v["callee_impl_hash"] for v in r["selected_cleanups"]] == [providers[k] for k in keys]
                effect = {"transfer":"transfer","finish":"destroy"}.get(key,"borrow")
                if key == "fallible":
                    effect = "transfer" if r["exit"] == "normal" else "destroy"
                    assert r.get("error_code") == (23 if effect == "destroy" else None)
                assert r["owner_exit"] == effect
                assert ("cleanup_sequence" in r) == (effect == "destroy")
        print("verified",len(checks),"mutation checks")
        warm = c.call("verify_workspace",scope(w))
        assert warm["report"]["ok"]
        pub = c.call("commit_workspace",scope(w))
        rows = c.call("inspect_spg",dict(package_name="nested",mode="raw"))["tables"]["functions"]
        replay = []
        for key,(mode,result,_) in FORMS.items():
            row = rows[ids[key]]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
            assert ids[key] == digest("llmlang-implementation/v2",dict(
                function_signature_hash=row["functionSignatureHash"],body_hash=row["bodyHash"],
                provided_contract_hash=ids["plain"],**TARGET))
            replay.extend(operation(ids,key,mode,result,row["canonicalBody"])[:1])
        ws = c.call("open_workspace",dict(package_name="nested"))
        edit = apply(c,ws,"named",replay)
        assert all(edit["identities"][k] == ids[k] for k in FORMS)
        assert c.call("commit_workspace",scope(edit))["version_hash"] == pub["version_hash"]
        checkout = clean_git_package(work/"git",pub)
        controls(c,c.call("open_workspace",dict(package_name="nested")),ids,providers)
    rustc = os.environ.get("RUSTC","rustc")
    for backend in ("file","sqlite"):
        with patch.dict(os.environ,{"RUSTC":capture_compiler(work,rustc)}), session(server,work/backend,backend) as c:
            assert c.call("import_package",{"path":str(checkout)})["version_hash"] == pub["version_hash"]
            assert c.call("inspect_spg",dict(package_name="nested",mode="raw"))["tables"]["functions"] == rows
            w = c.call("open_workspace",dict(package_name="nested"))
            assert c.call("verify_workspace",scope(w))["report"]["ok"]
            for level in (0,3):
                built = c.call("build_package",dict(package_name="nested",target="linux-x86_64",optimize=bool(level),
                                                       expected_version_hash=pub["version_hash"]))
                stale = deepcopy(built["build_inputs"])
                assert set(providers.values()) <= {b["impl_hash"] for b in stale["bindings"]}
                if level == 0:
                    next(b for b in stale["bindings"] if b["impl_hash"] == providers["part"])["impl_hash"] = providers["last"]
                    err = c.call("build_package",dict(package_name="nested",target="linux-x86_64",
                        optimize=False,expected_build_inputs=stale),succeeds=False)
                    assert err["code"] == "MissingDependency",err
                execute(work,built,level,rustc,providers,start)
            print(backend,pub["version_hash"],"O0/O3 and trace")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(),Path(tmp))
