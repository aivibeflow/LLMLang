#!/usr/bin/env python3
"""Run only the prospectively registered missing narrative control."""
import hashlib
import json
import os
from pathlib import Path
import resource
import subprocess
import sys
import time

HERE=Path(__file__).resolve().parent
ADDENDUM="6dee0e73f3115569dae2465143cdeee6856813d6"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(args, cwd):
    t = time.perf_counter_ns()
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    result = subprocess.run(args, cwd=cwd, env={"PATH":"/usr/bin:/bin","LC_ALL":"C"},
                            capture_output=True, timeout=45)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    return result, {"elapsed_ns":time.perf_counter_ns()-t,
                    "child_cpu_ns":round((after.ru_utime+after.ru_stime-before.ru_utime-before.ru_stime)*1e9)}


def main():
    producer = Path(sys.argv[1]).resolve()
    meta = json.loads((HERE / "protocol.json").read_bytes())["producer"]
    opts = meta["runner"]
    add = json.loads((HERE / "narrative-protocol.json").read_bytes())
    for name, expected in [("stories15M.bin",meta["checkpoint"]["sha256"]),
                           ("tokenizer.bin",opts["tokenizer_sha256"]),
                           ("run.c",opts["source_sha256"])]:
        assert digest(producer / name)==expected
    original = (HERE/"token_receipt.c").read_bytes()
    ext=(HERE/"narrative_receipt.c").read_bytes()
    assert original.replace(b"limit != 80 && limit != 0",b"limit != 80 && limit != 16 && limit != 0")==ext
    cc="/usr/bin/x86_64-linux-gnu-gcc-14"
    assert subprocess.check_output([cc,"--version"],text=True).splitlines()[0]==opts["compiler"]
    *flags,math=opts["options"]
    wrap=producer / "narrative-receipt"
    stock=producer / "narrative-stock"
    for src,out in [(HERE/"narrative_receipt.c",wrap),(producer/"run.c",stock)]:
        subprocess.run([cc,*flags,"-I",producer,"-o",out,src,math],check=True,timeout=45)
    prompt=add["prompt"]
    wrapper,timing=run([wrap,"./stories15M.bin","./tokenizer.bin",prompt,"16"],producer)
    assert wrapper.returncode==0 and not wrapper.stderr
    header,*rows=wrapper.stdout.decode("ascii").splitlines()
    tag,*ids=header.split()
    prompt_ids=[int(x) for x in ids]
    assert tag=="prompt" and prompt_ids[0]==1 and len(prompt_ids)+16<=256
    stopped=bool(rows and rows[-1]=="stop 1")
    if stopped:
        rows.pop()
    parts = []
    for row in rows:
        tag,n,fragment=row.split(" ",2)
        assert tag=="token" and 0<=int(n)<32000
        parts.append([int(n),fragment])
    assert len(parts)+int(stopped)<=16 and (stopped or len(parts)==16)
    fragments=[bytes.fromhex(x) for _,x in parts]
    visible=b"".join(x for x in fragments if len(x)!=1 or x[0] in {9,10,11,12,13,*range(32,127)})
    assert visible.strip()
    reference,ref_time=run([stock,"./stories15M.bin","-z","./tokenizer.bin","-s","37","-p","1","-t","0",
                            "-i",prompt,"-n",str(len(prompt_ids)-1+16)],producer)
    assert reference.returncode==0
    assert reference.stdout==prompt.encode()+visible+b"\n"
    print(json.dumps({"registration":ADDENDUM,"prompt":prompt,"limit":16,
                      "prompt_ids":prompt_ids,"pieces":parts,"stop":1 if stopped else None,
                      "wrapper_raw_ascii":wrapper.stdout.decode("ascii"),
                      "visible_hex":visible.hex(),"stock_stdout_hex":reference.stdout.hex(),
                      "wrapper_exit":wrapper.returncode,"stock_exit":reference.returncode,
                      "wrapper_binary_sha256":digest(wrap),"stock_binary_sha256":digest(stock),
                      "timing":{"wrapper":timing,"independent_stock":ref_time}},indent=2))


if __name__=="__main__":
    main()
