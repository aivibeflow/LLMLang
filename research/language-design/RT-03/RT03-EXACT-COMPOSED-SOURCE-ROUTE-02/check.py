"""Replay the maintained RT-03 frontend boundary and a parsed CPython reference workload."""
import argparse
import ast
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import signal
import subprocess
import sys
import tempfile
from dataclasses import asdict
from oracle import PROBES, expected

HERE=Path(__file__).resolve().parent
def load(n):return json.loads((HERE/n).read_bytes())
def digest(data):return hashlib.sha256(data).hexdigest()
def hexfile(p):
    with p.open("rb") as s:return hashlib.file_digest(s,"sha256").hexdigest()
def git(repo,*args):
    return subprocess.check_output(["git","-C",str(repo),*args])
def exact(repo,p,path):
    blob=p["git_blobs"][path]
    assert git(repo,"rev-parse",p["git_revision"]+":"+path).decode().strip()==blob
    return git(repo,"cat-file","blob",blob)
def outcome(lower,source,**opts):
    try:
        start,cfg=lower(source,**opts)
    except SyntaxError as ex:return {"frontend":"syntax-error","line":ex.lineno,"reason":ex.msg}
    except TypeError as ex:return {"frontend":"unsupported-option","reason":str(ex)}
    except ValueError as ex:
        assert type(ex).__name__=="UnsupportedSource"
        return {"frontend":"unsupported","reason":str(ex)}
    return {"frontend":"accepted","start":start,
            "nodes":len(cfg),"graph_sha256":digest(json.dumps([asdict(i) for i in cfg],sort_keys=True).encode())}
def execution(path,mode,deadline):
    proc=subprocess.Popen([sys.executable,"-B",str(path),mode],text=True,encoding="utf-8",env={"LC_ALL":"C"},
                          stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    expired=False
    try:
        stdout,stderr=proc.communicate(timeout=deadline)
    except subprocess.TimeoutExpired:
        expired=True
        proc.kill()
        stdout,stderr=proc.communicate()
    assert not stderr,stderr
    return {"status":"TIMEOUT_UNRESOLVED" if expired else "EXITED_OBSERVED",
            "killed_by_observer":expired,"process_returncode":proc.returncode,
            "ordered_stdout":stdout.splitlines(),"stderr":stderr}
def revision_claim(rev_hash,mode,observed,claim):
    if claim["source_sha256"]!=rev_hash:return "WRONG_SOURCE_REVISION"
    if claim["mode"]!=mode:return "WRONG_CASE"
    if observed["status"]=="TIMEOUT_UNRESOLVED":return "UNKNOWN_RETAINED"
    if observed["ordered_stdout"]!=claim["expected"]:return "MISMATCH"
    return "MATCHED_BOUNDED_EXECUTION"
def main():
    a=argparse.ArgumentParser();a.add_argument("repo",type=Path);a.add_argument("--preflight",action="store_true");args=a.parse_args()
    p=load("protocol.json")
    assert sys.version.split()[0]==p["local_python"]["version"]
    assert hexfile(Path(sys.executable))==p["local_python"]["executable_sha256"]
    f=p["frontend_path"]
    runtime_paths=p["runtime_files"]
    for name,sha in runtime_paths.items():assert hexfile(HERE/name)==sha
    mf=exact(args.repo,p,f)
    assert digest(mf)==p["frontend_file_sha256"]
    lines=exact(args.repo,p,"draft/src/server/lib.rs").decode("utf-8")
    process=exact(args.repo,p,"draft/src/server/process_contract.rs").decode("utf-8")
    boogie=exact(args.repo,p,"draft/src/server/boogie_verify.rs").decode("utf-8")
    dto=re.search(r"#\[derive\([^\n]+\)\]\n#\[serde\(deny_unknown_fields\)\]\nstruct RevisionInput\s*\{([^}]+)\}",lines)
    assert dto is not None
    dto_fields=re.findall(r"^\s*(\w+):\s*([^,]+),",dto[1],flags=re.M)
    assert [k for k,v in dto_fields]==["workspace_id","expected_revision","run_process_cases"]
    assert 'Duration::from_secs(5)' in process and '{"status":"TIMEOUT"}' in process
    assert 'const TIMEOUT_SECONDS: u64 = 30;' in boogie
    assert "process_contract::execute(self, program, &package, &cases)" in lines
    data={"baseline":p["git_revision"],"frontend_git_blob":p["git_blobs"][f],
           "local_python":p["local_python"],"production_route_static_only":{
               "revision_dto_deny_unknown_fields":True,"revision_dto_fields":dto_fields,
               "process_watchdog_s":5,"boogie_host_deadline_s":30,
               "production_server_called":False,"analyzer_budget_result":"NOT_AVAILABLE_ON_EXERCISED_MAINTAINED_ROUTE"},
          "source_and_frontend":{}, "isolated_frontend_controls":{}, "execution":{}, "claims":{}}
    with tempfile.TemporaryDirectory(prefix="rt03-maintained-frontend-") as tmp:
        path=Path(tmp)/"flow.py";path.write_bytes(mf)
        api=runpy.run_path(str(path));lower=api["lower"]
        probes=load("probes.json")
        assert set(probes)==set(PROBES)
        for name,source in probes.items():
            result=outcome(lower,source)
            w=PROBES[name]
            assert result["frontend"]==w["frontend"] and ("reason" not in w or result["reason"]==w["reason"])
            data["isolated_frontend_controls"][name]=result
        control=probes["simple-supported"]
        graph=lower(control)
        reference=api["execute"](graph,{"x":False,"y":False},{"token":False})
        assert reference["handle"]=="caller" and reference["slots"]=={"token":"released"}
        data["supported_scope"]={"control_compiles_and_executes":reference,
           "termination_budget_attempts":{str(n):outcome(lower,control,termination_budget=n) for n in p["analyst_budget_probes"]}}
        assert all(x["frontend"]=="unsupported-option" and "termination_budget" in x["reason"]
                   for x in data["supported_scope"]["termination_budget_attempts"].values())
        src={n:(HERE/f"workload-r{n}.py").read_text() for n in (2,3)}
        assert src[2].replace("FUEL = 2","FUEL = 3",1)==src[3]
        for fuel in (2,3):
            body=src[fuel]; file=HERE/f"workload-r{fuel}.py"
            parsed=ast.parse(body,filename=file.name)
            assert isinstance(compile(parsed,file.name,"exec"),type(compile("pass","","exec")))
            front=outcome(lower,body)
            assert front=={"frontend":"unsupported","reason":"Expected one plain function"}
            data["source_and_frontend"][str(fuel)]={"file_sha256":digest(body.encode()),"cp_python_parsed":True,
               "async_functions":sorted(n.name for n in ast.walk(parsed) if isinstance(n,ast.AsyncFunctionDef)),
               "loops":sum(isinstance(n,ast.While) for n in ast.walk(parsed)),"frontend":front}
            if args.preflight:continue
            for mode in ("finite","diverge"):
                seen=execution(file,mode,p["host_watchdog_seconds"])
                predicted=expected(fuel,mode)
                assert seen["ordered_stdout"]==predicted,(fuel,mode,seen)
                assert ((seen["status"]=="EXITED_OBSERVED" and seen["process_returncode"]==0) if mode=="finite" else
                        (seen["status"]=="TIMEOUT_UNRESOLVED" and seen["process_returncode"]==-signal.SIGKILL))
                tag=f"r{fuel}-{mode}"
                data["execution"][tag]=seen
                right={"source_sha256":digest(body.encode()),"mode":mode,"expected":predicted}
                stale=right|{"source_sha256":digest(src[5-fuel].encode())}
                wrongmode=right|{"mode":"other"}
                wrong=right|{"expected":[x for x in predicted if x!="unwind:caught"]}
                cases={"fresh":revision_claim(right["source_sha256"],mode,seen,right),
                       "stale":revision_claim(right["source_sha256"],mode,seen,stale),
                       "different_mode":revision_claim(right["source_sha256"],mode,seen,wrongmode),
                       "wrong_expected":revision_claim(right["source_sha256"],mode,seen,wrong)}
                assert cases=={"fresh":"MATCHED_BOUNDED_EXECUTION" if mode=="finite" else "UNKNOWN_RETAINED",
                               "stale":"WRONG_SOURCE_REVISION","different_mode":"WRONG_CASE",
                               "wrong_expected":"MISMATCH" if mode=="finite" else "UNKNOWN_RETAINED"}
                data["claims"][tag]=cases
    print(json.dumps(data,indent=2,sort_keys=True))
if __name__=="__main__":main()
