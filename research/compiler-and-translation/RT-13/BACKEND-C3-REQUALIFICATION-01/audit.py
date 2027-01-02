"""Independent roster, cross-mode witness and interval audit."""
import argparse
from hashlib import file_digest
import json
from pathlib import Path
from statistics import median
import subprocess

NATIVE=("shared-llvm-debug-O0","shared-llvm-release-O3","gcc-cpp-debug-Og","rust-release-O3","llvm-orc-O3","cranelift-speed")
LANES=("native","guest-shared","guest-separate","guest-cranelift","origin-refresh","orc-origins")

def sha(path):
    with path.open("rb") as f:
        return file_digest(f,"sha256").hexdigest()

def read(path):
    return json.loads(path.read_bytes())

def series(x):
    assert x and all(type(t) is int and t>0 for t in x)
    return {"n":len(x),"min_ns":min(x),"median_ns":median(x),"max_ns":max(x)}

def run(left, right, source):
    d=source/"research/compiler-and-translation/RT-13"
    archival_native=read(d/"MATCHED-BACKEND-MODES-01/evidence.json")
    archival_guest=read(d/"MODE-AARCH64-PORTABILITY-01/replay37.json")
    input_digest=archival_native["inputs_sha256"]
    oracle=archival_native["oracle_sha256"]
    assert oracle==archival_guest["reference_sha256"]
    native={n:[] for n in NATIVE}
    orc=[]
    builds={n:[] for n in NATIVE[:4]}
    guest={n:[] for n in NATIVE}
    guest_jit={n:[] for n in NATIVE[4:]}
    statuses={}
    for seed, folder in [(37,left),(91,right)]:
        status=read(folder/"status.json")
        assert status["seed"]==seed and tuple(status["lanes"])==LANES
        statuses[seed]={}
        for lane, record in status["lanes"].items():
            if record["returncode"]==0:
                assert record["stdoutSha256"]==sha(folder/(lane+".json"))
            statuses[seed][lane]=record["returncode"]
        if statuses[seed]["native"]==0:
            m=read(folder/"native.json")
            assert m["oracle_sha256"]==oracle and m["inputs_sha256"]==input_digest
            roster=[(x["trial"],x["profile"]) for x in m["samples"]]
            assert len(roster)==30 and set(roster)=={(t,n) for n in NATIVE for t in range(1,6)}
            for x in m["samples"]:
                n=x["profile"]
                assert x["cases"]==4596 and oracle==x["trace_sha256"]
                native[n].append(x["process_ns"])
                if n=="llvm-orc-O3":
                    assert 0<x["jit_ns"]<x["process_ns"]
                    orc.append(x["jit_ns"])
                else:
                    assert x["jit_ns"] is None
            for n in NATIVE:
                z=m["diagnostics"][n]
                e=z["diagnostic"]
                # Derive the expected witness directly from checked addition on its input.
                x,y,_=e["input"]
                assert -(1<<63)<=x+y<(1<<63) and x!=x+y
                assert e["expected"]=={"status":0,"out_slot":x+y,"effects":[x,x+y]}
                assert e["actual"]=={"status":0,"out_slot":x+y,"effects":[x+y,x]}
                assert z["mismatches"]==3661
                if n in builds:
                    builds[n].append(m["profiles"][n]["build_ns"])
        if statuses[seed]["guest-shared"]==0:
            g=read(folder/"guest-shared.json")
            for k in ("common_driver_sha256","guest_loader_sha256","case_sha256","reference_sha256"):
                assert g[k]==archival_guest[k],k
            for n,k in zip((NATIVE[0],NATIVE[1],NATIVE[4]),("aot_O0","aot_O3","orc_O3"),strict=True):
                z=g["samples"][k]; old=archival_guest["samples"][k]
                for field in ("retained_reference_cases","reversed_effect_mismatches","timed_checksum","warm_checksum"):
                    assert z[field]==old[field]
                guest[n].append(z["warm_elapsed_ns"])
                if n in guest_jit:
                    guest_jit[n].append(z["materialization_ns"])
        if statuses[seed]["guest-separate"]==0:
            g=read(folder/"guest-separate.json")
            assert g["driver_sha256"]==archival_guest["common_driver_sha256"]
            assert g["guest_loader_sha256"]==archival_guest["guest_loader_sha256"] and g["oracle_sha256"]==oracle
            assert g["cases"]==4596 and g["calls"]==4596000
            for n,k in zip((NATIVE[2],NATIVE[3]),("gnu_debug","rust_release"),strict=True):
                z=g["profiles"][k]
                assert z["llmlang_origin_lines"]==[2,7] and g["controls"][k]["reverse_mismatches"]==3661
                for f in ("timed_checksum","warm_checksum"):
                    assert z[f]==archival_guest["samples"]["aot_O3"][f]
                guest[n].append(z["warm_emulated_ns"])
            assert g["controls"]["rust_release"]["crossed_debuglink_refused"]
        if statuses[seed]["guest-cranelift"]==0:
            g=read(folder/"guest-cranelift.json")
            assert g["driver_sha256"]==archival_guest["common_driver_sha256"]
            assert g["loader_sha256"]==archival_guest["guest_loader_sha256"] and g["oracle_sha256"]==oracle
            assert g["cases"]==4596 and g["calls"]==4596000
            z=g["observations"]["reference"]
            assert g["observations"]["reverse"]["mismatches"]==3661
            assert "warm_ns" not in g["observations"]["reverse"]
            for f in ("timed_checksum","warm_checksum"):
                assert z[f]==archival_guest["samples"]["aot_O3"][f]
            guest[NATIVE[5]].append(z["warm_ns"])
            guest_jit[NATIVE[5]].append(z["materialization_ns"])
        if statuses[seed]["origin-refresh"]==0:
            r=read(folder/"origin-refresh.json")
            assert r["input_sha256"]==input_digest and set(r["aot"])==set(NATIVE[:4])
            assert r["expected_positions"]=={"base":[2,7],"edit":[2,9]}
            assert r["jit"]["base"]["cranelift_outputs"]==r["jit"]["edit"]["cranelift_outputs"]
        if statuses[seed]["orc-origins"]==0:
            r=read(folder/"orc-origins.json")
            assert r["cases_sha256"]==input_digest
            for p in r["phases"].values():
                assert p["cases"]==4596 and p["register_action"]==1 and p["unregister_action"]==2 and p["removed"]
    return {"statuses":statuses,"nativeProcess":{n:series(x) for n,x in native.items() if x},
        "nativeOrcInner":series(orc) if orc else None,"nativeAotPreparation":{n:series(x) for n,x in builds.items() if x},
        "guestWarm":{n:series(x) for n,x in guest.items() if x},"guestJitMaterialization":{n:series(x) for n,x in guest_jit.items() if x}}

if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("left",type=Path)
    p.add_argument("right",type=Path)
    p.add_argument("--checkout",required=True,type=Path)
    a=p.parse_args()
    print(json.dumps(run(a.left,a.right,a.checkout),indent=2,sort_keys=True))
