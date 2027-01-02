"""Independent archival free-output token, exact semantics, paired outcomes and cost replay."""
import argparse,hashlib,itertools,json,sys
from collections import Counter,defaultdict
from copy import deepcopy
from pathlib import Path
from backend import PROFILES,SENTINEL,engine,messages,node,grade,controls
from native import Native
from runner import HERE,dd,identity,load

def observe_good(trial,case):
    expected="unsupported" if case["target"] is None else "accepted"
    return trial["model"]["stop"] is not None and trial["judge"]["normalized"]["status"]==expected
def exact_trace(n,record,prompt,known):
    assert record["prompt"]==prompt
    pids=n.tokenize(prompt.encode("utf-8"),True);ki=n.tokenize(known);cap=n.cfg["cap"]
    assert pids==record["input_ids"] and ki==record["known_ids"] and bytes.fromhex(record["known_hex"])==known
    assert n.raw(ki)==known and n.cpp.detokenize(pids+ki,special=True)==prompt.encode()+known
    assert len(pids)+cap<=n.cfg["context"] and len(ki)+1<=cap
    ids=record["output_ids"]; eog=record["stop"]; output=ids+([] if eog is None else [eog])
    assert (eog is not None and eog in n.stop) or len(ids)==cap
    assert n.raw(ids)==n.cpp.detokenize(ids,special=False)==bytes.fromhex(record["raw_hex"])
    assert len(output)==len(record["trace"])<=cap and not set(ids)&set(n.skip+n.stop)
    for observed,pair in zip(output,record["trace"],strict=True):
        unmasked,selected=pair
        assert selected==observed and 0<=unmasked<len(n.pieces)
        assert (unmasked==selected)==(unmasked not in n.skip)
    assert record["forward_positions"]==len(pids)+len(ids)-int(eog is None and len(ids)==cap)
    assert record["wall_ns"]>=record["prefill_ns"]+record["decode_ns"]>0 and record["process_cpu_ns"]>0

def audit_semantics(raw,n,b):
    phase=raw["phase"]
    cases=load(phase+".json")
    assert [c["id"] for c in cases]==[r["id"] for r in raw["cases"]]
    if phase=="evaluation":
        older=load("qualification.json")
        for k in ("id","request"):
            assert not {c[k] for c in cases}&{c[k] for c in older}
        assert not {tuple(c["target"]) for c in cases if c["target"]}&{tuple(c["target"]) for c in older if c["target"]}
        assert Counter(c["family"] for c in cases if c["target"]) and sum(c["target"] is None for c in cases)==1
    totals={p:Counter() for p in PROFILES}; pairs=[]; unsupported=[]; max_known=0
    for i,(case,row) in enumerate(zip(cases,raw["cases"],strict=True)):
        supported=case["target"] is not None
        assert row["family"]==case["family"] and row["controls"]==controls(b,case)
        order=PROFILES[i%3:]+PROFILES[:i%3]
        assert tuple(rec["profile"] for rec in row["trials"])==order
        outcome={"task":case["id"],"family":case["family"]}
        for tr in row["trials"]:
            p=tr["profile"]; known=SENTINEL if not supported else b["render"](p,node(b,case["target"])).encode("ascii")
            first=tr["attempts"][0]; last=tr["attempts"][-1]; prev=None
            assert len(tr["attempts"])==(1 if observe_good(first,case) else 2)
            for j,rec in enumerate(tr["attempts"]):
                assert rec["index"]==j and rec["grade_ns"]>=0
                m=rec["model"]; exact_trace(n,m,messages(b,p,case,prev),known)
                prev=bytes.fromhex(m["raw_hex"])
                assert grade(b,p,case,prev)==rec["judge"]
                max_known=max(max_known,len(m["known_ids"])+1)
                totals[p].update({"model_calls":1,"repair_calls":j, "supported_calls":supported,"input_positions":len(m["input_ids"]),
                   "emitted_positions_including_stop":len(m["output_ids"])+(m["stop"] is not None),
                   "reported_output_bytes":len(prev),"scope_control_token_changes":sum(a!=z for a,z in m["trace"]),
                   "cap_events":m["stop"] is None, "presentation:"+rec["judge"]["presentation"]:1,
                   **{k:m[k] for k in ("forward_positions","wall_ns","process_cpu_ns","prefill_ns","decode_ns")},"grade_ns":rec["grade_ns"]})
            a=observe_good(first,case);z=observe_good(last,case)
            totals[p].update({"first_accepted":supported and a,"final_accepted":supported and z,
                  "actual_semantic_recovery":supported and not a and z,"unsupported_correct_first":not supported and a,
                  "unsupported_correct_final":not supported and z,
                  "raw_first_accepted":supported and first["model"]["stop"] is not None and first["judge"]["raw_strict"]["status"]=="accepted",
                  "first_status:"+first["judge"]["normalized"]["status"]:1,"final_status:"+last["judge"]["normalized"]["status"]:1})
            outcome[p]={"first":a,"final":z,"first_reason":first["judge"]["normalized"],"last_reason":last["judge"]["normalized"],
                "first_raw_reason":first["judge"]["raw_strict"],"last_raw_reason":last["judge"]["raw_strict"]}
        (pairs if supported else unsupported).append(outcome)
    comparison={}
    if phase=="evaluation":
        assert len(pairs)==8 and len(unsupported)==1
        families=sorted({row["family"] for row in pairs})
        assert len(families)==4 and all(sum(row["family"]==f for row in pairs)==2 for f in families)
        for left,right in itertools.combinations(PROFILES,2):
            result={}
            for stage in ("first","final"):
                grouped=defaultdict(list); regress=[]; improvements=[]
                for row in pairs:
                    delta=int(row[right][stage])-int(row[left][stage])
                    grouped[row["family"]].append(delta)
                    if delta==1:improvements.append(row["task"])
                    if delta==-1:regress.append(row["task"])
                v=sorted(sum(a for group in genes for a in grouped[group])/len(pairs)
                         for genes in itertools.product(families,repeat=len(families)))
                result[stage]={"right_minus_left":sum(map(sum,grouped.values()))/len(pairs),"empirical_range":[min(v),max(v)],
                      "family_resamples":len(v),"improvements":improvements,"regressions":regress}
            comparison[right+" minus "+left]=result
    qualified=all(t["final_accepted"]>=1 for t in totals.values()) if phase=="qualification" else None
    return {"phase":phase,"pairs":pairs,"unsupported":unsupported,"totals":totals,"qualified":qualified,"comparisons":comparison,
       "max_known_positions_with_eos":max_known,"model_setup_ns":raw["setup_ns"],
       "model_wall_ns_per_final_supported_accept":{p:t["wall_ns"]/t["final_accepted"] if t["final_accepted"] else None for p,t in totals.items()}}

def main():
    a=argparse.ArgumentParser();a.add_argument("model",type=Path);a.add_argument("receipt",type=Path)
    a.add_argument("--native-site",required=True);a.add_argument("--repo",type=Path,required=True);x=a.parse_args()
    sys.path.append(x.native_site)
    raw=json.loads(x.receipt.read_bytes());p=load("protocol.json");cfg=p["runtime"]
    assert dd(x.model)==cfg["model_sha256"] and identity()==raw["identity"]==load("runtime-lock.json")
    n=Native(x.model,cfg);assert n.inv==raw["tokenizer"]
    with engine(x.repo,p) as b:
        summary=audit_semantics(raw,n,b)
        refused=[]
        for i in range(6):
            changed=deepcopy(raw);first=changed["cases"][0]["trials"][0]["attempts"][0]
            if i==0:changed["cases"].pop()
            if i==1:first["model"]["input_ids"].pop()
            if i==2:first["model"]["raw_hex"]="00"
            if i==3:first["judge"]["normalized"]["status"]="invented"
            if i==4:first["model"]["trace"][0][1]=-1
            if i==5:first["model"]["forward_positions"]=0
            try:audit_semantics(changed,n,b)
            except (AssertionError,IndexError,ValueError):refused.append(i)
        assert len(refused)==6
    summary["ledger_mutations_refused"]=refused
    summary["receipt_sha256"]=hashlib.sha256(x.receipt.read_bytes()).hexdigest()
    print(json.dumps(summary,indent=2,sort_keys=True))
if __name__=="__main__":main()
