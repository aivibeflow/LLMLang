"""Audit only actually completed prefix arms of an interrupted RT-31 native qualification."""
import argparse,hashlib,json,sys
from collections import Counter
from pathlib import Path
from backend import PROFILES,SENTINEL,engine,node,messages,grade,controls
from native import Native
from runner import load,dd,identity
from audit import exact_trace,observe_good

p=argparse.ArgumentParser();p.add_argument("model",type=Path);p.add_argument("raw",type=Path)
p.add_argument("--native-site",required=True);p.add_argument("--repo",type=Path,required=True);a=p.parse_args()
sys.path.append(a.native_site); protocol=load("protocol.json"); cfg=protocol["runtime"]
r=json.loads(a.raw.read_bytes());assert r["phase"]=="qualification"
assert r["identity"]==identity()==load("runtime-lock.json") and dd(a.model)==cfg["model_sha256"]
n=Native(a.model,cfg);assert n.inv==r["tokenizer"]
cases=load("qualification.json"); assert 0<len(r["cases"])<=len(cases)
counts={profile:Counter() for profile in PROFILES}; journal=[]
with engine(a.repo,protocol) as b:
    for i,row in enumerate(r["cases"]):
        case=cases[i]; assert row["id"]==case["id"] and row["family"]==case["family"] and row["controls"]==controls(b,case)
        order=PROFILES[i%3:]+PROFILES[:i%3]
        assert 0<len(row["trials"])<=len(order)
        assert i==len(r["cases"])-1 or len(row["trials"])==len(order)
        for j,t in enumerate(row["trials"]):
            profile=t["profile"];assert profile==order[j]
            want=SENTINEL if case["target"] is None else b["render"](profile,node(b,case["target"])).encode("ascii")
            first=t["attempts"][0];assert len(t["attempts"])==(1 if observe_good(first,case) else 2)
            prev=None; rows=[]
            for k,rec in enumerate(t["attempts"]):
                native=rec["model"];assert k==rec["index"];exact_trace(n,native,messages(b,profile,case,prev),want)
                prev=bytes.fromhex(native["raw_hex"]); assert rec["judge"]==grade(b,profile,case,prev)
                count=counts[profile]
                count.update({"actual_completed_calls":1,"input_positions":len(native["input_ids"]),
                              "emitted_positions_including_stop":len(native["output_ids"])+(native["stop"] is not None),
                              "forward_positions":native["forward_positions"],"model_wall_ns":native["wall_ns"],
                              "model_process_cpu_ns":native["process_cpu_ns"]})
                rows.append({"attempt":k,"status":rec["judge"]["normalized"]["status"],
                            "terminal_stop":native["stop"] is not None,"wall_ns":native["wall_ns"]})
            journal.append({"id":case["id"],"profile":profile,"attempts":rows})
print(json.dumps({"receipt_sha256":hashlib.sha256(a.raw.read_bytes()).hexdigest(),"complete_arms":len(journal),
    "original_planned_arms":len(cases)*len(PROFILES),"completed_call_costs_only":counts,"observed_arms":journal,
    "qualification":"not assessed by this partial artifact; no held-out release"},indent=2,sort_keys=True))
