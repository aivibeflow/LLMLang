"""Reproduce the pinned RT-26 production and test-host source distinction."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

SERVER = "draft/src/server/"
TESTS = "draft/build/server/tests/"
STDLIB = "draft/packages/stdlib/"
REF_SCOPES = [SERVER, "draft/build/server/Cargo.toml", TESTS,
              ".github/workflows/llmlang-server-build.yml"]

def git(root, *args, allow_no_match=False):
    p = subprocess.run(["git", "-C", str(root), *args], check=False, capture_output=True, timeout=60)
    if p.returncode and not (allow_no_match and p.returncode == 1):
        raise RuntimeError((args, p.returncode, p.stderr.decode()))
    return p.stdout

def census(checkout, commit):
    assert git(checkout,"rev-parse",commit+"^{commit}").decode().strip()==commit
    pins={}
    def source(path):
        data=git(checkout,"show",f"{commit}:{path}")
        pins[path]={"sha256":sha256(data).hexdigest(),"bytes":len(data)}
        return data.decode()
    def lines(path, data, lexical, lo=0, hi=None):
        hits=[{"path":path,"line":i+1,"text":s.strip()} for i,s in enumerate(data.splitlines())
              if i>=lo and (hi is None or i<hi) and re.search(lexical,s)]
        assert hits, (path,lexical)
        return hits
    def region(path, data, start, end, lexical):
        low=data.index(start)
        high=data.index(end,low+len(start))
        lo=data.count("\n",0,low)
        hi=data.count("\n",0,high)
        return lines(path,data,lexical,lo,hi)
    p=SERVER+"native_local_tasks.rs"
    scheduler=source(p)
    submit=region(p,scheduler,"    fn submit_movable(","    pub struct MovableChildI64",
                  r"fn submit_movable|scope:|computation:|receipt:|if |return None|state\.admit")
    assert [x["text"] for x in submit if x["text"].startswith("if ")]==["if !state.admission_open || state.dispatch_aborted {"]
    entry=region(p,scheduler,"    pub fn task_submit_movable_child_i64","    pub fn task_movable_child_completion",
                 r"task_submit_movable_child_i64|scope:|computation:|submit_movable\(")
    cancel=region(p,scheduler,"    fn request_admitted_task_cancel(","    struct Registration",
                  r"request_cancel|return false|true")
    receipt=region(p,scheduler,"    pub fn task_take_movable_result_i64(","    pub fn task_close_movable_admission",
                   r"try_recv|is_ready|Result|TaskAlreadyJoined")
    dynamic=region(p,scheduler,"    pub fn task_run_movable_scope_i64(","    pub async fn task_switch_worker",
                    r"drive_movable|spawn\(Worker::")
    assert any("worker, None, false" in x["text"] for x in dynamic)
    offload=region(p,scheduler,"    fn submit_offload<R: BlockingValue>","if pool.sender.as_ref().unwrap().try_send(job).is_err()",
                    r"context\.blocking\.as_ref\(\)\?|start_blocking|finish_blocking")
    provider=SERVER+"mediated_read.rs"
    adapter=source(provider)
    ledger=SERVER+"read_quota.rs"
    source(ledger)
    harness=TESTS+"stdlib_io_fixtures.py"
    fixture=source(harness)
    fixture_lines=lines(harness,fixture,r'"read_quota", "mediated_read"|llmlang_managed_read_fixture|include!.*native_local_tasks')
    adapter_lines=lines(provider,adapter,r"llmlang_managed_read_fixture|struct Managed(ReadBinding|DelegatedRead)|QueuedRead::new\(&self.ledger|crate::managed_executor::task_offload_i64")
    assert re.search(r"#\[cfg\(all\(test, llmlang_managed_read_fixture\)\)\]\s*pub\(super\) struct ManagedDelegatedRead",adapter)
    lib=SERVER+"lib.rs"
    root_lib=source(lib)
    assert not re.search(r"\b(read_quota|mediated_read)\b",root_lib)
    e=SERVER+"native.rs"
    emitter=source(e)
    includes=re.findall(r'include_str!\("([^"]+)"\)',emitter)
    assert "native_local_tasks.rs" in includes and not {"read_quota.rs","mediated_read.rs"}.intersection(includes)
    builtin=SERVER+"builtin.rs"
    signature=region(builtin,source(builtin),'                "task_submit_movable_child_i64" => (',
                     '                "task_movable_child_completion" => (',
                     r'task_submit_movable_child_i64|MovableScopeRef')
    assert any('&["scope", "task"]' in v["text"] for v in signature)
    pattern=r"read_quota|mediated_read|ManagedReadBinding|ManagedDelegatedRead|llmlang_managed_read_fixture"
    refs=[]
    for line in git(checkout,"grep","-n","-I","-E",pattern,commit,"--",*REF_SCOPES).decode().splitlines():
        _,path,num,excerpt=line.split(":",3)
        refs.append({"path":path,"line":int(num),"text":excerpt.strip()})
    source_hooks=[r for r in refs if r["path"].startswith(SERVER) and r["path"] not in {provider,ledger}]
    lease_path=SERVER+"live_lease.rs"
    lease=source(lease_path)
    assert [(r["path"],r["text"]) for r in source_hooks]==[
        (lease_path,"#[cfg(all(test, llmlang_managed_read_fixture))]"),
        (p,"#[cfg(llmlang_managed_read_fixture)]"),
    ],source_hooks
    assert re.search(r'#\[cfg\(all\(test, llmlang_managed_read_fixture\)\)\]\s*#\[path = "managed_live_lease.rs"\]\s*pub\(super\) mod managed;',lease)
    impl=scheduler[scheduler.index("    #[cfg(test)]\n    impl TaskCompletion {"):]
    assert re.search(r"#\[cfg\(llmlang_managed_read_fixture\)\]\s*#\[inline\(never\)\]\s*pub\(crate\) fn current_for_read_fixture",impl[:650])
    assert any(r["path"]==harness and "--test" in r["text"] for r in refs)
    assert any(r["path"]==TESTS+"mediated_read.rs" and "mod mediated_read" in r["text"] for r in refs)
    interfaces=json.loads(source(STDLIB+"interfaces.json"))
    bindings=json.loads(source(STDLIB+"bindings.json"))
    implementations=json.loads(source(STDLIB+"functions.json"))
    public={}
    for name,callee in [("stdlib.io.read_exact","stdlib::io::read"),("stdlib.io.read","syscalls::read")]:
        i,=[x for x in interfaces if x["name"]==name]
        b,=[x for x in bindings if x["interfaceHash"]==i["interfaceHash"]
            and (x["arch"],x["os"])==("x86_64","linux")]
        f,=[x for x in implementations if x["implHash"]==b["implHash"]]
        body=f["canonicalBody"]
        assert callee+"(" in re.sub(r"\s","",body)
        assert not re.search(pattern,body)
        public[name]={"source_callee":callee,"implHash":b["implHash"],
                      "interfaceHash":i["interfaceHash"],"versionHash":b["versionHash"],
                      "body_sha256":sha256(body.encode()).hexdigest()}
    return {"commit":commit,"pins":pins,"builtin_signature":signature,"ordinary_child":entry,
            "ordinary_admission":submit,"cancel_ack":cancel,"result_receiver":receipt,
            "dynamic_scope":dynamic,"offload_context":offload,"test_harness":fixture_lines,
            "managed_provider":adapter_lines,"reference_inventory":refs,
            "test_gated_component_hooks":source_hooks,
            "non_test_connector_hits_in_scanned_source":[],
            "public_linux_x86_64_reads":public}

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("checkout",type=Path)
    ap.add_argument("protocol",type=Path)
    a=ap.parse_args()
    p=json.loads(a.protocol.read_bytes())
    report={label:census(a.checkout,commit) for label,commit in p["commits"].items()}
    assert report["main"]["public_linux_x86_64_reads"]==report["research"]["public_linux_x86_64_reads"]
    print(json.dumps(report,indent=2,sort_keys=True))

if __name__=="__main__":
    main()
