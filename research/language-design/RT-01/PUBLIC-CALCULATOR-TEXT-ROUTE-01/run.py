"""Qualification only: ordinary import of original existing public package and projections."""
import argparse
from hashlib import sha256
from pathlib import Path
import json
import os
from shutil import copy2
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE=Path(__file__).resolve().parent
LANES=("as-checked-in","authoritative-no-debug","whole-text-projection")
DEPS=("builtin","syscalls","darwin_io","stdlib")
PROJECT="0003-calculator"

def h(data):
    return sha256(data).hexdigest()

def tool_value(envelope):
    return envelope.get("structuredContent") or json.loads(envelope["content"][0]["text"])

def file_inventory(root):
    return {p.relative_to(root).as_posix():h(p.read_bytes()) for p in sorted(root.rglob("*")) if p.is_file()}

def keep(name,lane):
    if lane=="authoritative-no-debug":
        return not (name.endswith(".json") and not name.endswith(".index.json") and name not in {"package.json","manifest.json"})
    if lane=="whole-text-projection":
        return not name.endswith(".dump")
    return True

class Tap:
    def __init__(self,response,frame,project):
        self.response,self.frame,self.project=response,frame,project
    def __getattr__(self,k):
        return getattr(self.response,k)
    def __enter__(self):
        self.response.__enter__()
        return self
    def __exit__(self,*args):
        if "start" in self.frame:
            assert self.response.status==202
            self.read()
        return self.response.__exit__(*args)
    def read(self,*args,**kwargs):
        raw=self.response.read(*args,**kwargs)
        data=self.project(raw)
        self.frame.update({"response_utf8":data.decode(), "response_original_sha256":h(raw),
                           "response_sha256":h(data),"elapsed_ns":perf_counter_ns()-self.frame.pop("start")})
        return raw

def run_lane(src,server,lane,parent):
    import mcp_client
    from mcp_test_daemon import daemon
    original=src/"draft/examples"/PROJECT
    before=file_inventory(original)
    frames=[]
    with TemporaryDirectory(prefix="qualify-calculator-",dir=parent) as d:
        root=Path(d)
        phase=root/"package"/PROJECT
        phase.mkdir(parents=True)
        for name in before:
            if keep(name,lane):
                dest=phase/name
                dest.parent.mkdir(parents=True,exist_ok=True)
                copy2(original/name,dest)
        retained=file_inventory(phase)
        want=json.loads((phase/"package.json").read_text())
        def project(data):
            return data.replace(str(root).encode(),b"/disposable-study").replace(str(src).encode(),b"/pinned-source")
        class Recorder(mcp_client.HttpTransport):
            def _open(self,method,data,deadline):
                start=perf_counter_ns()
                res=super()._open(method,data,deadline)
                if method!="POST":return res
                safe=project(data)
                row={"request_utf8":safe.decode(),"request_sha256":h(safe),"request_original_sha256":h(data),
                     "status":res.status,"start":start}
                frames.append(row)
                return Tap(res,row,project)
        with daemon(str(server),"--state-dir",str(root/"state"),"--state-store","memory") as endpoint:
            transport=Recorder(*endpoint)
            try:
                rpc=mcp_client.Client(transport,60)
                def call(name,args):
                    x=rpc.call_tool(name,args)
                    return not x.get("isError",False),tool_value(x)
                def need(name,args):
                    ok,res=call(name,args)
                    assert ok,(name,res)
                    return res
                roster = rpc.request("tools/list")
                templates = rpc.request("resources/templates/list")
                dep=[need("import_package",{"path":str(src/"draft/packages"/name)}) for name in DEPS]
                catalog_before=need("inspect_spg",{})
                ok,subject=call("import_package",{"path":str(phase)})
                catalog_after=need("inspect_spg",{})
                payload={"lane":lane,"retained":retained,"original":before,"imports":dep,"before":catalog_before,
                         "after":catalog_after,"import_ok":ok,"expected_snapshot":want["snapshot_id"],
                         "version":want["selection"]["version"],"tools":roster,"resources":templates}
                if not ok:
                    payload["stop_scope"]="ordinary import refused"
                    payload["result"]=json.loads(project(json.dumps(subject).encode()))
                else:
                    snapshot=subject["snapshot_id"]
                    payload["result"]=subject
                    opened=need("open_workspace",{"snapshot_id":snapshot})
                    inspected=need("inspect_workspace",{"workspace_id":opened["workspace_id"]})
                    payload["opened"]=opened
                    payload["inspected"]=inspected
                    art=need("build_package",{"snapshot_id":snapshot,"target":"linux-x86_64","optimize":False})
                    binary=Path(art["artifact"])
                    evaluator=root/"external-evaluator"
                    evaluator.mkdir()
                    start=perf_counter_ns()
                    observed=subprocess.check_output([sys.executable,"-I","-B",str(HERE/"judge.py"),str(binary)],
                                                     cwd=evaluator,env={"PATH":"/usr/bin:/bin"},timeout=90)
                    payload["native"]=json.loads(observed)
                    payload["judge_elapsed_ns"]=perf_counter_ns()-start
                    payload["artifact_sha256"]=h(binary.read_bytes())
                    payload["build"]=json.loads(project(json.dumps(art).encode()))
                assert before==file_inventory(original)
                assert retained==file_inventory(phase)
                payload["frames"]=frames
            finally:
                transport.close()
    final=json.loads(project(json.dumps(payload).encode()))
    text=json.dumps(final,sort_keys=True,separators=(",",":"))
    assert "/tmp/" not in text and "Authorization: Bearer" not in text
    return text

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--source",type=Path,required=True)
    p.add_argument("--server",type=Path,required=True)
    p.add_argument("--scratch",type=Path,required=True)
    p.add_argument("--output",type=Path,required=True)
    a=p.parse_args()
    sys.path[:0]=[str(a.source/"draft/build/server"),str(a.source/"draft/build/server/tests")]
    lock=json.loads((HERE/"pins.json").read_bytes())
    assert h(a.server.read_bytes())==lock["server_sha256"]
    for rel,want in lock["named_files"].items():
        assert h((a.source/rel).read_bytes())==want
    for rel,inventory in lock["package_inventories"].items():
        assert file_inventory(a.source/rel)==inventory
    with a.output.open("x",encoding="utf-8") as f:
        for lane in LANES:
            f.write(run_lane(a.source.resolve(),a.server.resolve(),lane,a.scratch.resolve())+"\n")
            f.flush()
            os.fsync(f.fileno())

if __name__=="__main__":
    main()
