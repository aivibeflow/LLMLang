"""Ordinary MCP records with mixed field widths, exact word casts and cleanup."""
from copy import deepcopy
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from unified_nested_cleanup import definitions, reset, capture_compiler
from unified_invariant_constructor import ABI, TARGET, apply, create, digest, field, public_function, run_native_witness, scope, session
from unified_stdlib_byte_sequence_e2e import clean_git_package

KINDS = {"part":"U8","branch":"Bool","last":"U16","whole":"IWord"}
CLEAN = {"part":"11u8","branch":"true","last":"13u16","whole":"14i64 as IWord"}
MAKE = """{
    Record_WHOLE {
        base: Record_BRANCH {
            first: Record_PART { part_value: 255u8, other: 17u8, delta: -128i8 },
            branch_value: true, level: -32768i16
        },
        tail: Record_LAST { last_value: 65535u16, code: -2147483648i32, count: 4294967295u32 },
        whole_value: 4294967296i64 as IWord, limit: 18446744073709551615u64 as UWord,
        bits: 18446744073709551615u64
    }
}"""
SWAP = """{
    let old = p.base.first.part_value;
    p.base.first.part_value = p.base.first.other;
    if stop { return old; }
    p.base.first.other = old;
    return p.base.first.part_value;
}"""
FORMS = {
    "swap": ("exclusive","U8",SWAP),
    "finish": ("owned","U8",SWAP),
    "signed": ("shared","IWord","{ return p.whole_value; }"),
    "fallible": ("owned","result",SWAP.replace("return old;", "return Err(23i32);")
                 .replace("return p.base.first.part_value;", "Ok(p)")),
    "read": ("shared","I16","{ return p.base.level; }"),
    "flag": ("shared","Bool","{ return p.base.branch_value; }"),
    "count": ("shared","U32","{ return p.tail.count; }"),
    "limit": ("exclusive","UWord","{ let old = p.limit; p.tail.count = 5u32; p.limit = 7u64 as UWord; return old; }"),
    "moveout": ("owned","owner","{ p.base.level = -1i16; p.tail.code = -1i32; p.whole_value = 6i64 as IWord; return p; }"),
}


def layout():
    rows = definitions()
    for key, kind in KINDS.items():
        rules, = [r for r in rows if r.get("id") == key+"rules"]
        rules["state_signature"]["roles"][0]["shape"]["fields"][0]["type"] = kind
        pred = rules["rules"][0]["predicate"]
        if key == "branch":
            rules["rules"][0]["predicate"] = field("branch_value")
        if key == "part":
            pred["operator"] = "le"
            pred["right"]["value"] = 255
        declaration, = [r for r in rows if r.get("id") == key]
        declaration["fields"][-1]["type"] = kind
        extra = {"part":[("other","U8"),("delta","I8")], "branch":[("level","I16")],
                 "last":[("code","I32"),("count","U32")], "whole":[("limit","UWord"),("bits","U64")]}
        declaration["fields"].extend(dict(name=name,type=ty) for name,ty in extra[key])
    return rows


def ops(ids,key,mode,result,body):
    owner = '{"struct_impl_hash":"' + ids["whole"] + '"}'
    if result == "result":
        result = '{"result":[' + owner + ',"I32"]}'
    arg = owner if mode == "owned" else '{"borrow":"' + mode + '","type":' + owner + '}'
    params = "" if mode == "factory" else "p: "+arg + (", stop: Bool" if "if stop" in body else "")
    for member in KINDS:
        body = body.replace("Record_"+member.upper(),"Record_"+ids[member])
    entries = public_function("nested",key,f'({params}) -> {owner if result == "owner" else result}',body)
    entries[0]["provided_contract"] = entries[1]["public_contract"] = ids["plain"]
    entries[0].update(TARGET)
    entries[2].update(TARGET)
    return entries


def replay(work,level,rustc,releases):
    # Observe the selected providers in a second compilation, leaving the
    # original artifact and the emitter's drop glue unchanged.
    text = (work/f"input{level}.rs").read_text()
    for key, pin in releases.items():
        pattern = r"(fn\s+llmlang_source_"+pin+r"\s*\(\s*(\w+)\s*:[^{}]*?\{)([^{}]*)(\})"
        def trace(m):
            leaf = m[2]+"."+key+"_value"
            return m[1]+f"let old = {leaf} as i128;"+m[3]+f'crate::log("{key}",old,{leaf} as i128);'+m[4]
        text,n = re.subn(pattern,trace,text)
        assert n == 1
    text += """
extern crate std as observe;
type Event = (&'static str,i128,i128);
static TRACE: observe::sync::Mutex<observe::vec::Vec<Event>> =
    observe::sync::Mutex::new(observe::vec::Vec::new());
fn log(k:&'static str,old:i128,new:i128) { TRACE.lock().unwrap().push((k,old,new)); }
pub fn events() -> observe::vec::Vec<Event> { core::mem::take(&mut *TRACE.lock().unwrap()) }
"""
    src, lib = work/f"trace{level}.rs", work/f"libtrace{level}.rlib"
    src.write_text(text)
    subprocess.run([rustc,"--edition=2021","--target","x86_64-unknown-linux-gnu","--crate-name","llmlang_native",
                    "--crate-type","rlib","-C","target-cpu=x86-64","-C","overflow-checks=yes",
                    "-C",f"opt-level={level}",str(src),"-o",str(lib)],check=True,timeout=60)
    return {"artifact":str(lib)}


def native(work,built,level,rustc,releases):
    uses = "".join(f"use llmlang_native::{built['exports']['nested.'+key]} as {key};\n" for key in ["make",*FORMS])
    for tracing in (False,True):
        def events(whole,part):
            return f"""assert_eq!(llmlang_native::events(),vec![
                ("whole",{whole},14),("branch",1,1),("part",{part},11),("last",65535,13)]);""" if tracing else ""
        src = uses + f"""
fn main() {{
    let mut p = make();
    use core::mem::{{size_of_val,align_of_val}};
    assert_eq!((size_of_val(&p),align_of_val(&p)),(48,8));
    assert_eq!((size_of_val(&p.base),size_of_val(&p.tail)),(6,12));
    assert_eq!(core::ptr::addr_of!(p.whole_value) as usize - core::ptr::addr_of!(p) as usize,24);
    assert_eq!(core::ptr::addr_of!(p.limit) as usize - core::ptr::addr_of!(p) as usize,32);
    assert_eq!(read(&p),i16::MIN);
    assert!(flag(&p));
    assert_eq!(p.base.first.delta,i8::MIN);
    assert_eq!(p.tail.code,i32::MIN);
    assert_eq!(count(&p),u32::MAX);
    assert_eq!(p.bits,u64::MAX);
    assert_eq!(signed(&p),4294967296i64);
    assert_eq!(limit(&mut p),u64::MAX);
    assert_eq!((p.limit,p.tail.count),(7,5));
    assert_eq!(swap(&mut p,false),17);
    assert_eq!(p.base.first.other,255);
    let owner = moveout(p);
    assert_eq!((owner.base.level,owner.tail.code,owner.whole_value),(-1,-1,6));
    drop(owner);
    {events(6,17)}
    assert!(matches!(fallible(make(),true),Err(23)));
    {events(4294967296,17)}
    let returned = fallible(make(),false).unwrap();
    assert_eq!(returned.base.first.other,255);
    drop(returned);
    {events(4294967296,17)}
    assert_eq!(finish(make(),true),255);
    {events(4294967296,17)}
    assert_eq!(finish(make(),false),17);
    {events(4294967296,17)}
}}
"""
        target = replay(work,level,rustc,releases) if tracing else built
        run_native_witness(work,target,level,"mixed"+str(tracing),src)


def controls(c,ws,ids,releases):
    bad = [
        ("factory","owner",MAKE.replace("255u8","256u8")),
        ("factory","owner",MAKE.replace("-128i8","-129i8")),
        ("factory","owner",MAKE.replace("4294967295u32","4294967296u32")),
        ("factory","owner",MAKE.replace(" as UWord","")),
        ("factory","owner",MAKE.replace(" as IWord"," as UWord")),
        ("factory","owner",MAKE.replace("65535u16","65535u32")),
        ("shared","U64",FORMS["read"][2]),
        ("exclusive","U8",SWAP.replace("p.base.first.other","p.tail.last_value")),
        ("exclusive","UWord",FORMS["limit"][2].replace("7u64 as UWord","p.bits")),
        ("exclusive","U8",SWAP.replace("p.base.first.other","p.base.other")),
        ("shared","U8",SWAP),
        ("shared","UWord",FORMS["signed"][2]),
        ("exclusive","U8",SWAP.replace("return old;", "return 1u16;")),
        ("exclusive","U8",SWAP.replace("return old;", "return old + 1u16;")),
        ("owned","U8",SWAP.replace("let old","let stolen = p.tail; let old")),
    ]
    for i,form in enumerate(bad):
        err = apply(c,ws,f"invalid{i}",ops(ids,"bad",*form)[:1],succeeds=False)
        assert err["code"] == "ValidationFailed",err
    for i,profile in enumerate([dict(abi="linux-i686-sysv",version=1),dict(ABI,version=2)]):
        op = dict(op="put_structure_layout",id="bad",structure=ids["whole"],target_abi_profile=profile,
            fields=[dict(name=key,options=[dict(layout_hash=ids[n+"layout"])]) for key,n in
                    [("base","branch"),("tail","last")]])
        err = apply(c,ws,f"abi{i}",[op],succeeds=False)
        assert err["code"] == "ValidationFailed",err
    print(len(bad)+2,"invalid type, ownership or layout controls")
    # This previously failed during parsing. Check the admitted expression
    # against the complete U8 range, including 255, before allowing commit.
    change = ops(ids,"swap","exclusive","U8",SWAP.replace("return old;", "return old + 1u8;"))
    change[2]["expected_implementation"] = ids["swap"]
    overflow = apply(c,ws,"early_overflow",change)
    result = c.call("verify_workspace",scope(overflow))["report"]
    assert not result["ok"]
    failed = [r for r in result["report"]["state_mutation_checks"] if r["status"] == "REJECTED"]
    assert failed and all(r["exit"] == "early" and r["overflow"]["op"] == "add"
                          and r["before"]["base.first.part_value"] == 255 for r in failed)
    assert c.call("commit_workspace",scope(overflow),succeeds=False)["code"] == "VerificationFailed"
    for i,key in enumerate(["make","moveout","cleanup"]):
        if key == "cleanup":
            edit = reset("whole",ids,10)
            edit[0]["canonical_body"] = "{ self.whole_value = 0i64 as IWord; }"
            edit[2]["expected_implementation"] = releases["whole"]
        else:
            edit = ops(ids,key,"factory" if i == 0 else "owned","owner",
                       MAKE.replace("true","false") if i == 0 else FORMS[key][2].replace("6i64","0i64"))
            edit[2]["expected_implementation"] = ids[key]
        staged = apply(c,c.call("open_workspace",dict(package_name="nested")),"counter"+str(i),edit)
        result = c.call("verify_workspace",scope(staged))
        assert not result["report"]["ok"]
        checks = result["report"]["report"]["state_"+("construction" if i==0 else "mutation")+"_checks"]
        failed = [r for r in checks if r["status"] == "REJECTED"]
        assert failed and all(r["implementation_hash"] == staged["identities"][edit[0]["id"]] for r in failed)
        if i:
            assert int(failed[0]["before"]["whole_value"]) > 0 and int(failed[0]["after"]["whole_value"]) == 0
        assert c.call("commit_workspace",scope(staged),succeeds=False)["code"] == "VerificationFailed"
        if key == "cleanup":
            from unified_parameter_discovery import exact, query
            params = [exact("Bool"),exact({"struct_impl_hash":ids["whole"]},"value")]
            assert query(c,scope(staged),params)["matches"]
            assert not query(c,scope(staged),params,runtime_profile="auto")["matches"]
        print(key,"invariant rejected")


def exercise(server,work):
    with session(server,work/"author") as c:
        base = apply(c,create(c,"nested"),"layout",layout())
        # Both workspaces select the same package-local declarations.
        peer = apply(c,create(c,"nested"),"layout",layout())
        assert peer["workspace_id"] != base["workspace_id"]
        assert peer["identities"] == base["identities"]
        ids = base["identities"]
        drops = []
        for key, value in CLEAN.items():
            entries = reset(key,ids,10)
            entries[0]["canonical_body"] = entries[0]["canonical_body"].replace("10i64",value)
            drops.extend(entries)
        released = apply(c,base,"release",drops)
        peer = apply(c,peer,"release",drops)
        assert peer["identities"] == released["identities"]
        releases = {k:released["identities"][k+"release"] for k in KINDS}
        w = apply(c,released,"factory",ops(ids,"make","factory","owner",MAKE))
        ids.update(w["identities"])
        for key, form in FORMS.items():
            print(key)
            w = apply(c,w,key,ops(ids,key,*form))
            ids.update(w["identities"])
        result = c.call("verify_workspace",scope(w))
        report = result["report"]["report"]
        assert result["report"]["ok"],str(report)[:480]
        checks = report["state_mutation_checks"]
        assert checks and all(r["status"] == "VERIFIED" for r in checks)
        for r in checks + report["state_construction_checks"]:
            if r["implementation_hash"] in [releases[k] for k in KINDS if k != "whole"]:
                continue
            evidence = r["record_words"]
            if r["implementation_hash"] in [ids[k] for k in FORMS]:
                assert r["root_layout_hash"] == ids["wholelayout"]
                expected = [releases[k] for k in ("whole","branch","part","last")]
                assert [c["callee_impl_hash"] for c in r["selected_cleanups"]] == expected
                assert ("cleanup_sequence" in r) == (r["owner_exit"] == "destroy")
            assert evidence["target_abi_profile"] == ABI and evidence["word_bits"] == 64
            assert evidence["size_bytes"] == evidence["alignment_bytes"] == 8
            assert evidence["layouts"] == {ids["wholelayout"]:ids["whole"]}
        for key in FORMS:
            assert any(r["implementation_hash"] == ids[key] for r in checks)
        assert {(r["exit"],r["owner_exit"]) for r in checks if r["implementation_hash"] == ids["fallible"]} == {("early","destroy"),("normal","transfer")}
        print(len(checks),"mutation checks",len(report["state_construction_checks"]),"construction checks")
        warm = c.call("verify_workspace",scope(w))["report"]["report"]
        assert warm["state_mutation_checks"] == checks
        assert warm["reused_state_checks"] >= len(checks),warm["reused_state_checks"]
        print("warm state checks",warm["reused_state_checks"])
        pub = c.call("commit_workspace",scope(w))
        rows = c.call("inspect_spg",dict(package_name="nested",mode="raw"))["tables"]["functions"]
        replay_ops = []
        for key,(mode,result,_) in dict(FORMS,make=("factory","owner",MAKE)).items():
            row = rows[ids[key]]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
            assert ids[key] == digest("llmlang-implementation/v2",dict(
                function_signature_hash=row["functionSignatureHash"],body_hash=row["bodyHash"],
                provided_contract_hash=ids["plain"],**TARGET))
            replay_ops.extend(ops(ids,key,mode,result,row["canonicalBody"])[:1])
        ws = c.call("open_workspace",dict(package_name="nested"))
        # The renamed binding resolves to the same semantic identity, whose
        # retained named text is immutable in an existing package.
        renamed = ops(ids,"swap","exclusive","U8",SWAP.replace("old","saved"))[:1]
        reused = apply(c,ws,"rename",renamed)
        assert reused["identities"]["swap"] == ids["swap"]
        address = dict(workspace_id=ws["workspace_id"],mode="raw")
        assert c.call("inspect_spg",address)["tables"]["functions"] == rows
        assert c.call("verify_workspace",scope(reused))["report"]["ok"]
        # The independent workspace has no retained spelling to reuse.
        err = apply(c,peer,"rename",renamed,succeeds=False)
        assert err["message"] == "conflicting immutable implementation", err
        edited = apply(c,reused,"replay",replay_ops)
        assert all(edited["identities"][key] == ids[key] for key in [*FORMS,"make"])
        assert c.call("commit_workspace",scope(edited))["version_hash"] == pub["version_hash"]
        checkout = clean_git_package(work/"git",pub)
        controls(c,c.call("open_workspace",dict(package_name="nested")),ids,releases)
    rustc = os.environ.get("RUSTC","rustc")
    prior = None
    for backend in ("file","sqlite"):
        with patch.dict(os.environ,{"RUSTC":capture_compiler(work,rustc)}),session(server,work/backend,backend) as c:
            assert c.call("import_package",{"path":str(checkout)})["version_hash"] == pub["version_hash"]
            assert c.call("inspect_spg",dict(package_name="nested",mode="raw"))["tables"]["functions"] == rows
            ws = c.call("open_workspace",dict(package_name="nested"))
            assert c.call("verify_workspace",scope(ws))["report"]["ok"]
            from unified_parameter_discovery import exact, query
            params = [exact("Bool"),exact({"struct_impl_hash":ids["whole"]},"value")]
            required = ["lang.cleanup","lang.type.i64","lang.type.u64"]
            def find(features):
                return query(c,dict(package_name="nested"),params,runtime_profile="auto",only_features=features)["matches"]
            for feature in required:
                assert not find([f for f in required if f!=feature])
            matches = find(required)
            assert {r["impl_hash"] for r in matches} == {ids["finish"],ids["fallible"]},matches
            assert all(r["eligibility"]["required_features"] == required for r in matches)
            for level in (0,3):
                args = dict(package_name="nested",target="linux-x86_64",optimize=bool(level),
                            expected_version_hash=pub["version_hash"])
                built = c.call("build_package",args)
                receipts = built["build_inputs"]["word_receipts"]
                if prior is None:
                    prior = receipts
                assert prior == receipts
                for key in [*FORMS,"make"]:
                    r = receipts[ids[key]]
                    assert r["body_hash"] == rows[ids[key]]["bodyHash"]
                    assert r["record_layouts"][ids["whole"]] == ids["wholelayout"]
                    for sign in ("signed","unsigned"):
                        assert r[sign]["target_abi_profile"] == ABI and r[sign]["word_bits"] == 64
                if level == 0:
                    for changed in ("width","layout","abi","cleanup"):
                        stale = deepcopy(built["build_inputs"])
                        r = stale["word_receipts"][ids["limit"]]
                        if changed == "cleanup":
                            next(b for b in stale["bindings"] if b["impl_hash"] == releases["part"])["impl_hash"] = releases["last"]
                        elif changed == "width":
                            r["unsigned"]["word_bits"] = 32
                        elif changed == "layout":
                            r["record_layouts"][ids["whole"]] = ids["partlayout"]
                        else:
                            r["signed"]["target_abi_profile"]["abi"] = "linux-i686-sysv"
                        err = c.call("build_package",dict(args,expected_build_inputs=stale),succeeds=False)
                        assert err["code"] == "MissingDependency",err
                native(work,built,level,rustc,releases)
            print(backend,pub["version_hash"],"O0/O3 and cleanup trace")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(),Path(tmp))
