"""Compile the maintained 4.34 semantic bridge from the fresh binding and available upstream objects."""
from graphlib import TopologicalSorter
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from audit import BINDING, sha
from imported import model
from inventory import inventory

assert __debug__
repo,gate,work = [Path(p).resolve() for p in sys.argv[1:4]]
mode = sys.argv[4]
assert mode in ("program","refutation")
inv = inventory(repo)
assert "Cpc.SmtModel" in inv["objects"]
if mode=="refutation":
    assert "Cpc.Proofs.TypePreservation.Nonvacuity" in inv["objects"]
work.mkdir()
verification = repo/"verification"
library = work/"library"
model.combine_libraries(repo,library)
upstream = model.capture(["lake","env","printenv","LEAN_PATH"],verification).strip()
env=dict(os.environ,LEAN_NUM_THREADS="1",LEAN_PATH=os.pathsep.join([str(work),str(library),upstream]))
trace=json.loads((gate/"trace.json").read_bytes())
sources = {p.stem:p for root in (BINDING,BINDING/"upstream-model") for p in root.glob("*.lean")}
built = {}
for step in trace["steps"]:
    if "-o" not in step["args"]:
        continue
    _,obj,source = step["args"]
    assert step["exit"]==0 and sha((BINDING/source).read_bytes()) == step["source"]
    name = Path(source).stem
    shutil.copyfile(gate/"bind"/obj,work/obj)
    built[name] = sha((work/obj).read_bytes())
root = "LogosUpstreamProgram" if mode=="program" else "LogosSourceRefutation"
graph = {}
def visit(name):
    if name in built or name in graph:
        return
    imports = re.findall(r"(?m)^import (\w+)$",sources[name].read_text())
    graph[name] = [n for n in imports if n in sources and n not in built]
    for n in graph[name]:
        visit(n)
visit(root)
records = []
for name in TopologicalSorter(graph).static_order():
    obj = work/(name+".olean")
    file = work/sources[name].name
    shutil.copyfile(sources[name],file)
    cmd = ["lean","-j1","-DwarningAsError=true",f"--root={work}","-o",str(obj),str(file)]
    proc = subprocess.run(cmd,cwd=verification,env=env,capture_output=True,text=True,timeout=300)
    records.append(dict(name=name,source=sha(file.read_bytes()),exit=proc.returncode,stdout=proc.stdout,stderr=proc.stderr))
    result = dict(inputs=built,model=inv["objects"]["Cpc.SmtModel"],steps=records)
    (work/"receipt.json").write_text(json.dumps(result,indent=2,sort_keys=True))
    print(name,proc.returncode,proc.stdout[-400:],flush=True)
    assert proc.returncode==0 and not proc.stderr,proc
