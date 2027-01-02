#!/usr/bin/env python3
"""Transparent certificate child observer only; exact bytes pass through."""
import json,os,sys,time
from pathlib import Path
args=sys.argv[1:]
name=Path(sys.argv[0]).name
target=os.environ["ACTUAL_"+name.upper()]
begin=time.monotonic_ns()
pid=os.fork()
if not pid:
    os.execv(target,[target,*args])
_,status,usage=os.wait4(pid,0)
end=time.monotonic_ns()
out={"tool":name,"entry":args[:1],"start_ns":begin,"elapsed_ns":end-begin,
     "maxrss_kib":usage.ru_maxrss,"status":os.waitstatus_to_exitcode(status)}
# Only passed standard file basenames may be read here.
for f in ("query.smt2","proof.alethe"):
    p=Path(f)
    if p.is_file():out[f+"_bytes"]=p.stat().st_size
with open(os.environ["CHILD_TOOL_JOURNAL"],"a",encoding="utf-8") as stream:
    stream.write(json.dumps(out,sort_keys=True)+"\n")
sys.exit(out["status"] if out["status"]>=0 else 1)
