"""Ordinary gate and route used by the experimental producer; no model imports here."""
import argparse
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE=Path(__file__).resolve().parent
PROJECTS=json.loads((HERE/"projects.json").read_bytes())
BASE=json.loads((HERE/"baseline-cases.json").read_bytes())
PINS=json.loads((HERE/"pins.json").read_bytes())
DEPS=("builtin","syscalls","darwin_io","stdlib")
ORDER=("baseline","positive","body-only","contract-only")

def sha(b): return hashlib.sha256(b).hexdigest()
def value(y): return y.get("structuredContent") or json.loads(y["content"][0]["text"])
def stop(name): return {"local":name}
def scope(row): return {"workspace_id":row["workspace_id"],"expected_revision":row["revision"]}
def packet(row,key,ops): return {**scope(row),"idempotency_key":key,"operations":ops}

def initialize(src,server):
    for rel,want in PINS["files"].items():
        assert sha((src/rel).read_bytes())==want,rel
    assert sha(server.read_bytes())==PINS["server_sha256"]
    sys.path[:0]=[str(src/"draft/build/server"),str(src/"draft/build/server/tests")]

class Tap:
    def __init__(self,res,frame,canon):
        self.res,self.frame,self.canon=res,frame,canon
    def __getattr__(self,k): return getattr(self.res,k)
    def __enter__(self): self.res.__enter__();return self
    def __exit__(self,*args):
        if "start" in self.frame:
            assert self.res.status==202
            self.read()
        return self.res.__exit__(*args)
    def read(self,*args,**kwargs):
        raw=self.res.read(*args,**kwargs)
        safe=self.canon(raw)
        self.frame.update({"response_utf8":safe.decode(),"response_sha256":sha(safe),
                           "response_unprojected_sha256":sha(raw),"elapsed_ns":perf_counter_ns()-self.frame.pop("start")})
        return raw

class Session:
    def __init__(self,src,endpoint,root,frames):
        from mcp_client import Client,HttpTransport
        def canonical(b):
            return b.replace(str(root).encode(),b"/disposable-study").replace(str(src).encode(),b"/pinned-source")
        self.project=canonical
        class Recorder(HttpTransport):
            def _open(self,method,data,deadline):
                start=perf_counter_ns()
                res=super()._open(method,data,deadline)
                if method!="POST": return res
                safe=canonical(data)
                frame={"request_utf8":safe.decode(),"request_sha256":sha(safe),"request_unprojected_sha256":sha(data),
                       "http":res.status,"start":start}
                frames.append(frame)
                return Tap(res,frame,canonical)
        self.transport=Recorder(*endpoint)
        self.client=Client(self.transport,90)
        self.root=root
    def call(self,tool,args):
        res=self.client.call_tool(tool,args)
        return not res.get("isError",False),value(res)
    def need(self,tool,args):
        ok,res=self.call(tool,args)
        assert ok,(tool,res)
        return res
    def resource(self,ws,table,identifier):
        uri=ws["resource_uri"]+"/object/"+table+"/"+identifier
        result=self.client.request("resources/read",uri=uri)["contents"][0]
        assert result["uri"]==uri
        return json.loads(result["text"])
    def judge(self,name,mode,snapshot):
        build=self.need("build_package",{"snapshot_id":snapshot,"target":"linux-x86_64","optimize":False})
        artifact=Path(build["artifact"])
        work=self.root/"judge"
        work.mkdir(exist_ok=True)
        start=perf_counter_ns()
        truth=json.loads(subprocess.check_output([sys.executable,"-I","-B",str(HERE/"native_judge.py"),name,mode,str(artifact)],
                                                 cwd=work,env={"PATH":"/usr/bin:/bin"},timeout=60))
        return {"judge":truth,"judge_ns":perf_counter_ns()-start,"artifact_sha256":sha(artifact.read_bytes()),
                "artifact_snapshot_id":snapshot,"accepted":all(x["match"] for x in truth)}
    def close(self): self.transport.close()

@contextmanager
def shell(src,server,scratch,frames):
    from mcp_test_daemon import daemon
    with TemporaryDirectory(dir=scratch,prefix="public-context-") as tmp:
        root=Path(tmp)
        with daemon(str(server),"--state-dir",str(root/"state"),"--state-store","memory") as endpoint:
            session=Session(src,endpoint,root,frames)
            try:
                yield session
            finally:
                session.close()

def start(s,src,name):
    for d in DEPS:
        dep=src/"draft/packages"/d
        i=s.need("import_package",{"path":str(dep)})
        assert i["snapshot_id"]==json.loads((dep/"package.json").read_text())["snapshot_id"]
    package=PROJECTS[name]["package"]
    root=src/"draft/examples"/package
    i=s.need("import_package",{"path":str(root)})
    assert i["snapshot_id"]==PROJECTS[name]["snapshot"]
    ws=s.need("open_workspace",{"snapshot_id":i["snapshot_id"]})
    assert ws["base_snapshot"]==PROJECTS[name]["snapshot"] and ws["revision"]==0 and ws["version"]=="1"
    b,=json.loads((root/"bindings.json").read_bytes())
    f,=(f for f in json.loads((root/"functions.json").read_bytes()) if f["implHash"]==b["implHash"])
    assert f["implHash"]==b["implHash"]
    fresource=s.resource(ws,"functions",f["implHash"])
    resource_contract=s.resource(ws,"interfaces",b["interfaceHash"])
    interfaces=resource_contract["row"]
    assert fresource["row"]["canonical_body"]==f["canonicalBody"]
    pinned={"start":ws,"source":fresource["row"]["canonical_body"],"body_content_hash":fresource["content_hash"],
            "impl":f["implHash"],"provided":f["providedContractHash"],"public":interfaces["public_contract_hash"],
            "interface":b["interfaceHash"],"signature_hash":f["functionSignatureHash"],
            "signature":next(x["functionSignatureContent"] for x in json.loads((root/"function_signatures.json").read_bytes()) if x["functionSignatureHash"]==f["functionSignatureHash"]),
            "name":interfaces["name"]}
    assert pinned["name"]==package+".main"
    return pinned

def changes(pinned,name,body,observations,ver,attempt):
    mode=PROJECTS[name]
    updated=any(r["id"] in observations and observations[r["id"]]!=r.get("stdout") for r in BASE[name])
    rules=[{"kind":"process_case","predicate":{**old,**({"stdout":observations[old["id"]]} if old["id"] in observations else {})}} for old in BASE[name]]
    provided=pinned["provided"]
    public=pinned["public"]
    result=[]
    if updated:
        result.append({"op":"put_contract","id":"new_contract","rules":rules})
        public=stop("new_contract")
        if pinned["provided"]==pinned["public"]:
            provided=public
    if body != pinned["source"] or provided!=pinned["provided"]:
        result.append({"op":"put_function","id":"new_body","signature":pinned["signature"],"canonical_body":body,
                       "provided_contract":provided})
        impl=stop("new_body")
    else:
        impl=pinned["impl"]
    if updated:
        result.append({"op":"put_interface","id":"same_named_interface","name":pinned["name"],"public_contract":public})
        interface=stop("same_named_interface")
    else:
        interface=pinned["interface"]
    result.append({"op":"bind","interface":interface,"implementation":impl,"expected_implementation":pinned["impl"]})
    if impl != pinned["impl"]:
        result.append({"op":"remove_object","table":"functions","identity":pinned["impl"],"expected_hash":pinned["body_content_hash"]})
    result.append({"op":"set_version","version":ver,"expected_version":"1"})
    return packet(pinned["start"],"case-"+str(attempt),result)

def qualify(s,src,name,arm):
    p=start(s,src,name)
    baseline=s.need("inspect_spg",{})
    if arm=="baseline":
        candidate=p["start"]
    else:
        fixture=PROJECTS[name]
        old,new=fixture["body_old"],fixture["body_new"]
        assert p["source"].count(old)==1
        body=p["source"] if arm=="contract-only" else p["source"].replace(old,new)
        contract=fixture["expected_after"] if arm!="body-only" else {}
        stage=changes(p,name,body,contract,"2",arm)
        candidate=s.need("apply_change_set",stage)
    r=s.need("verify_workspace",{**scope(candidate),"run_process_cases":True})["report"]
    verdict={"preview_ok":r["ok"],"preview_status":r["report"]["status"],
             "process_status":r["report"]["process_status"],"snapshot_before":p["start"]["base_snapshot"],
             "process_cases":len(r["report"]["process_cases"]),"candidate_revision":candidate["revision"]}
    if arm=="baseline":
        verdict.update(s.judge(name,"old",p["start"]["base_snapshot"]))
    else:
        ok,com=s.call("commit_workspace",{**scope(candidate),"run_process_cases":True})
        verdict.update({"commit_ok":ok,"candidate_snapshot":com.get("snapshot_id"),"commit_code":com.get("code")})
        if ok:
            verdict.update(s.judge(name,"changed",com["snapshot_id"]))
        else:
            verdict["catalog_unchanged"]=baseline==s.need("inspect_spg",{})
            verdict["check_failures"]=[(x["kind"],x["evidence"]["case"]["id"]) for x in com["verification"]["failures"] if x["kind"]=="process-case"]
    assert {"name": PROJECTS[name]["package"], "version": "1", "snapshot_id":p["start"]["base_snapshot"]} in s.need("inspect_spg",{})["packages"]
    return verdict

def write(path,row):
    with path.open("a",encoding="utf-8") as f:
        text=json.dumps(row,sort_keys=True,separators=(",",":"))
        assert "/tmp/" not in text and "Authorization: Bearer" not in text
        f.write(text+"\n");f.flush();os.fsync(f.fileno())

def main():
    parser=argparse.ArgumentParser()
    for key in ("source","server","scratch","output"):
        parser.add_argument("--"+key,type=Path,required=True)
    a=parser.parse_args()
    assert not a.output.exists()
    initialize(a.source,a.server)
    for name in PROJECTS:
        for arm in ORDER:
            f=[]
            with shell(a.source,a.server,a.scratch,f) as s:
                try:
                    result=qualify(s,a.source,name,arm)
                except Exception as e:
                    write(a.output,{"kind":"gate-incomplete","case":name,"arm":arm,"error":s.project(str(e).encode()).decode(),"frames":f})
                    raise
                write(a.output,{"kind":"gate","case":name,"arm":arm,"result":result,"frames":f})

if __name__=="__main__":
    main()
