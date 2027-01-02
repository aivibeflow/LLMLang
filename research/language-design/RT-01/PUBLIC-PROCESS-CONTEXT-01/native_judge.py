"""Independent existing CLI judge: literal public histories plus disjoint regression."""
import json
import os
from pathlib import Path
import subprocess
import sys

HERE=Path(__file__).resolve().parent
data=json.loads((HERE/"projects.json").read_text())
base=json.loads((HERE/"baseline-cases.json").read_text())
name, mode, artifact=sys.argv[1:]
project=data[name]
cases=[] 
for row in base[name]:
    case={**row}
    if mode == "changed" and case["id"] in project["expected_after"]:
        case["stdout"]=project["expected_after"][case["id"]]
    cases.append(case)
cases += [{"id":x["id"],"args":x["args"],"stdin":x["stdin"],"stdout":x["after" if mode=="changed" else "before"],"stderr":"","exit":0,"stdout_sink":"capture"} for x in project["extra"]]
output=[]
for c in cases:
    with open("/dev/full","wb",buffering=0) as full:
        broken=None
        try:
            if c["stdout_sink"]=="broken_pipe":
                rd, broken=os.pipe()
                os.close(rd)
            sink={"capture":subprocess.PIPE,"full":full,"broken_pipe":broken}[c["stdout_sink"]]
            p=subprocess.run([os.fsencode(artifact),*map(bytes.fromhex,c["args"])],input=bytes.fromhex(c["stdin"]),
                             stdout=sink,stderr=subprocess.PIPE,check=False,env={},timeout=5)
        finally:
            if broken is not None:
                os.close(broken)
    observed={"id":c["id"],"exit":p.returncode,"stdout":None if p.stdout is None else p.stdout.hex(),"stderr":p.stderr.hex()}
    assert p.returncode>=0
    ok=(p.returncode!=0 if c["exit"]=="nonzero" else p.returncode==c["exit"])
    ok &= "stdout" not in c or c["stdout"]==observed["stdout"]
    ok &= "stderr" not in c or c["stderr"]==observed["stderr"]
    output.append({**observed,"match":ok})
print(json.dumps(output,sort_keys=True,separators=(",",":")))
