"""Stock verification and exact fresh/repeat receipt metrics."""
import argparse,hashlib,json,os,shutil,subprocess,sys,tempfile,time
from pathlib import Path
from contextlib import contextmanager
from unittest.mock import patch
HERE=Path(__file__).resolve().parent
PROTOCOL=json.loads((HERE/'protocol.json').read_bytes())
C=json.loads((HERE/'subject.json').read_bytes())
def norm(x):return json.dumps(x,sort_keys=True,separators=(",",":"),ensure_ascii=True)
def sha(p):
    with p.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def journal(p):
    return [json.loads(row) for row in p.read_text().splitlines()] if p.exists() else []
def cache(p):
    return [{"key":str(q.relative_to(p)),"sha256":sha(q),"size":q.stat().st_size,
             "rows":json.loads(q.read_bytes()).get("rows",[]) if q.parent==p else []}
            for q in sorted(p.rglob("*")) if q.is_file() and not q.name.startswith(".")]
def nativecounter():
    for name in ("CLOCK_MONOTONIC_RAW",):
        assert hasattr(time,name)
    a=time.monotonic_ns();b=time.clock_gettime_ns(time.CLOCK_MONOTONIC_RAW)
    time.sleep(.025)
    x=time.clock_gettime_ns(time.CLOCK_MONOTONIC_RAW)-b
    y=time.monotonic_ns()-a
    assert min(x,y)>=24_000_000 and abs(x-y)<5_000_000
    return {"sleep_requested_ns":25_000_000,"clock_raw_ns":x,"monotonic_ns":y}
def author(client):
    from mcp_e2e import apply_request, local, read_object
    from state_mutation_target import binary,field
    name=C["namespace"];record=name+"."+C["record"]; us=C["type"];m=C["member"]
    draft=client.call("create_package",{"name":name,"language_version":C["edition"]})
    def put(id,contract):
        return {"op":"put_interface","id":"public","name":name+"."+id,"public_contract":local(contract)}
    options=[
        {"op":"set_version","version":C["version"],"expected_version":None},
        {"op":"put_contract","id":"plain","rules":[]},
        {"op":"put_state_contract","id":"invariant","kind":"structure",
         "state_signature":{"roles":[{"name":"self","shape":{"fields":[{"path":[m],"type":us}]}}]},
         "rules":[{"kind":"invariant","check_boundary":"operation_exit",
                   "predicate":binary("le",field(m),{"op":"int","value":C["upper"]})}]},
        {"op":"put_structure","id":"record","name":record,"parents":[],"fields":[{"name":m,"type":us}],
         "copy_policy":"copyable","contract_hash":local("invariant")},
        {"op":"bind_structure","name":record,"structure":local("record"),"expected_structure":None},
        {"op":"put_function","id":"place","signature":C["signature"],"canonical_body":C["body"],"provided_contract":local("plain")},
        put("place","plain"),
        {"op":"bind","interface":local("public"),"implementation":local("place"),"expected_implementation":None}]
    w=client.call("apply_change_set",apply_request(draft["workspace_id"],draft["revision"],"shelf-contract",options))
    ids=w["identities"]; base=f"llmlang://workspace/{w['workspace_id']}/object"
    fn=read_object(client,f"{base}/functions/{ids['place']}")["row"]
    decl=read_object(client,f"{base}/structures/{ids['record']}")["row"]
    rules=client.call("inspect_spg",{"workspace_id":w["workspace_id"],"table":"contract_rules"})["tables"]["contract_rules"]
    inv=[r for r in rules.values() if r["contractHash"]==ids["invariant"]]
    return w,{"function":fn,"record":decl,"rule":inv,"identities":ids}
def rss(pid):
    s=Path(f"/proc/{pid}/status").read_text()
    pos=[int(row.split()[1]) for row in s.splitlines() if row.startswith("VmHWM:")]
    assert len(pos)==1
    return pos[0]
def phase(client,w,pid,log,children,qlogs,receipt):
    from mcp_e2e import scope
    before={"events":len(journal(log)),"children":len(journal(children)),"rss":rss(pid),"receipts":cache(receipt)}
    wires0={p.name:p.read_bytes() for p in qlogs.iterdir()}
    t0=time.monotonic_ns()
    raw0=time.clock_gettime_ns(time.CLOCK_MONOTONIC_RAW)
    reply=client.call("verify_workspace",scope(w))
    raw1=time.clock_gettime_ns(time.CLOCK_MONOTONIC_RAW)
    t1=time.monotonic_ns()
    after={"rss":rss(pid),"receipts":cache(receipt)}
    def append(old,current):
        assert current.startswith(old);return current[len(old):].decode()
    streams=[append(wires0.get(p.name,b""),p.read_bytes()) for p in sorted(qlogs.iterdir())]
    return {"monotonic_start_ns":t0,"monotonic_end_ns":t1,"outer_elapsed_raw_ns":raw1-raw0,
            "daemon_hwm_before_kib":before["rss"],"daemon_hwm_after_kib":after["rss"],
            "receipts_before":before["receipts"],"receipts_after":after["receipts"],
            "journal":journal(log)[before["events"]:],"child_journal":journal(children)[before["children"]:],
            "solver_wire":[q for q in streams if q],"reply":reply}
def pair(exe,root,instrument,tools):
    from mcp_e2e import read_endpoint,server,stop_suite_daemon
    from package_certificates_target import traced_z3
    root.mkdir()
    stock,qs=traced_z3(root)
    logs=root/"phases";child=root/"children";state=root/"catalog"; cfg={"Z3":str(stock)}
    if instrument:cfg["LLMLANG_TIMING_JOURNAL"]=str(logs)
    if tools:
        cfg["CHILD_TOOL_JOURNAL"]=str(child)
        for name,path in tools.items():
            w=root/name
            shutil.copy(HERE/"observe-tool.py",w)
            w.chmod(0o700)
            cfg["LLMLANG_CERTIFICATE_"+name.upper()]=str(w)
            cfg["ACTUAL_"+name.upper()]=str(path)
    else:
        assert shutil.which("cvc5") is None and shutil.which("carcara") is None
    assert "LLMLANG_TIMING_JOURNAL" not in os.environ
    with patch.dict(os.environ,cfg):
        try:
            with server(exe,state) as client:
                pid=read_endpoint(state)["pid"]
                w,scope=author(client)
                return {"scope":scope,"cold":phase(client,w,pid,logs,child,qs,state/"proof-cache"),
                        "warm":phase(client,w,pid,logs,child,qs,state/"proof-cache")}
        finally:stop_suite_daemon(state)
def main():
    p=argparse.ArgumentParser()
    p.add_argument("source",type=lambda v:Path(v).resolve(strict=True))
    p.add_argument("server",type=lambda v:Path(v).resolve(strict=True))
    p.add_argument("scratch",type=lambda v:Path(v).resolve())
    p.add_argument("archive",type=lambda v:Path(v).resolve())
    a=p.parse_args()
    assert sha(a.server)==PROTOCOL["server_sha256"]
    for rev in ("build_revision","baseline"):
        assert subprocess.check_output(["git","-C",str(a.source),"rev-parse",PROTOCOL[rev]+":draft"],text=True).strip()==PROTOCOL["common_draft_tree"]
    sys.path[:0]=[str(a.source/"draft/build/server/tests"),str(a.source/"draft/build/server")]
    assert a.archive.exists()==False
    a.scratch.mkdir()
    assert all(k not in os.environ for k in ("LLMLANG_CERTIFICATE_CVC5","LLMLANG_CERTIFICATE_CARCARA"))
    lock=json.loads((HERE/"tool-lock.json").read_bytes())
    tools={}
    for n in ("cvc5","carcara"):
        h=lock["certificates"].get(n)
        if h:
            tool=Path(os.environ["BENCH_"+n.upper()]).resolve(strict=True)
            assert sha(tool)==h
            tools[n]=tool
    assert len(tools) in (0,2)
    z=Path(shutil.which(os.environ.get("Z3","z3"))).resolve(strict=True)
    assert sha(z)==lock["z3_sha256"]
    cpu=max(os.sched_getaffinity(0));os.sched_setaffinity(0,{cpu})
    out={"cpu":cpu,"clock_control":nativecounter(),"binary":sha(a.server),"tools":lock,"warmup":None,"pairs":[],"control":None}
    def save():a.archive.write_text(norm(out)+"\n")
    out["warmup"]=pair(a.server,a.scratch/"warmup",True,tools);save()
    for i in range(6):
        out["pairs"].append(pair(a.server,a.scratch/f"pair{i}",True,tools));save()
    out["control"]=pair(a.server,a.scratch/"control",False,tools);save()
if __name__=="__main__":main()
