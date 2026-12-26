"""Reconstruct live COPRO selection and staged held-out pair/repair outcome without new inference."""
import argparse,hashlib,itertools,json,math,sys
from collections import Counter,defaultdict
from copy import deepcopy
from pathlib import Path
from outlines_core import Index
from outlines_core.json_schema import build_regex_from_schema
from judge import verdict,reference
from native import Native,walk
from runner import (HERE,SCHEMAS,FIELDS,KNOWN_CANDIDATE,PREFIX,brief,candidate_prompt,dd,dumps,edit_prompt,identity,load)

def count(row):return len(row["output_ids"])+(row["stop"] is not None)
def pass_edit(row):return row["stop"] is not None and row["semantic"]["accepted"]
def tally(rows):
    out=Counter()
    for a in rows:
        out.update({"actual_calls":1,"input_positions":len(a["input_ids"]),"emitted_including_stop":count(a),
                    "bytes":len(bytes.fromhex(a["raw_hex"])),**{k:a[k] for k in ("wall_ns","cpu_ns","matcher_ns","prefill_ns","decode_ns")}})
    return out
def audit_controls(data,c,n,index):
    table=data["controls"][c["ticket"]]
    assert set(table)=={"reference","binding","scope","order","quota"}
    for k,v in table.items():
        raw=bytes.fromhex(v["payload"])
        assert n.tokenize(raw)==v["ids"] and n.byte_sequence(v["ids"])==raw
        assert walk(index,v["ids"],n.eos) and verdict(raw,c)==v["judge"]
        assert v["judge"]["accepted"]==(k=="reference")
        if k=="order":assert v["judge"]["after"]==table["reference"]["judge"]["after"]
def audit_native(r,n,m,exact_prompt,k,cfg):
    assert r["prompt"]==exact_prompt and r["cap"]==cfg[k]
    p=r["prompt"].encode("utf-8");ii=n.tokenize(p,True);raw=bytes.fromhex(r["raw_hex"]);known=bytes.fromhex(r["known_hex"])
    assert ii==r["input_ids"] and len(ii)+r["cap"]<=cfg["context"]
    assert raw==n.byte_sequence(r["output_ids"])==n.cpp.detokenize(r["output_ids"],special=False)
    ki=n.tokenize(known)
    assert n.cpp.detokenize(ii+ki,special=True)==p+known and n.byte_sequence(ki)==known
    assert ki==r["known_ids"] and len(ki)+1<=r["cap"] and walk(m,ki,n.eos)
    assert r["wall_ns"]>=r["prefill_ns"]+r["decode_ns"]+r["matcher_ns"]>0 and r["cpu_ns"]>0
    observed=r["output_ids"]+([] if r["stop"] is None else [r["stop"]])
    assert len(observed)==len(r["trace"])<=r["cap"]
    state=m.get_initial_state()
    for h,t in zip(r["trace"],observed,strict=True):
        s,unmasked,chosen,allowed=h
        allow=m.get_allowed_tokens(state)
        assert s==state and len(allow)==allowed and chosen==t and t in allow
        assert (chosen==unmasked)==(unmasked in allow)
        if t==n.eos:assert m.is_final_state(state)
        else:
            state=m.get_next_state(state,t);assert state is not None
    if r["stop"] is not None:assert r["stop"]==n.eos and walk(m,r["output_ids"],n.eos)
    elif len(observed)<r["cap"]:assert not m.get_allowed_tokens(state)

def analyze(o,n,idx,protocol):
    cfg=protocol["runtime"];base=protocol["baseline_instruction"];arm_orig="baseline";arm_chosen="selected"
    cases=load(o["phase"]+".json")
    lookup={c["ticket"]:c for c in cases}
    for c in cases:audit_controls(o,c,n,idx["edit"])
    actual=o["attempts"]
    summary={"phase":o["phase"],"actual_cost":tally(actual),"cost_setup_ns":o["setup_ns"],"cost_compile_ns":o["compile_ns"],
             "max_fit_with_eos":max(len(x["known_ids"])+1 for x in actual)}
    if o["phase"]=="development":
        first,*tasks=actual
        assert first["role"]=="proposal" and first["original"]==base and first["stop"] is not None
        audit_native(first,n,idx["candidate"],candidate_prompt(first["framework_instruction"],base),"propose_cap",cfg)
        assert first["known_hex"]==KNOWN_CANDIDATE.hex()
        suggestion=json.loads(bytes.fromhex(first["raw_hex"]))
        cand=suggestion[FIELDS[0]].strip('"').strip()
        assert suggestion[FIELDS[1]]==PREFIX and cand
        assert [r["ticket"] for r in tasks]==[c["ticket"] for c in cases]*2
        assert [r["instruction"] for r in tasks]==[cand]*len(cases)+[base]*len(cases)
        scores=[];dev_cost={};acc={}
        for name in (cand,base):
            rows=[r for r in tasks if r["instruction"]==name]
            if cand==base:rows=rows[:len(cases)]
            for r in rows:
                c=lookup[r["ticket"]]
                audit_native(r,n,idx["edit"],edit_prompt(name,brief(c)),"edit_cap",cfg)
                assert r["semantic"]==verdict(bytes.fromhex(r["raw_hex"]),c)
            acc[name]=sum(map(pass_edit,rows));dev_cost[name]=tally(rows)
            cap=cfg["edit_cap"];big=1+len(cases)*cap
            ticks=sum(int(pass_edit(row))*big+cap-count(row) for row in rows)
            score=round(100*ticks/(len(cases)*(big+cap)),2)
            if name not in [s["instruction"] for s in scores]:scores.append({"instruction":name,"prefix":PREFIX,"score":score})
        scores.sort(key=lambda a:a["score"],reverse=True)
        assert len(scores)==len(o["scores"])
        for a,b in zip(scores,o["scores"],strict=True):
            assert a["instruction"]==b["instruction"] and a["prefix"]==b["prefix"] and math.isclose(a["score"],b["score"],abs_tol=.011)
        winner=scores[0]["instruction"];qualified=winner!=base and acc[winner]>=2
        assert winner==o["selected"] and o["winner_accepted"]==acc[winner] and qualified==o["qualified"]
        summary.update({"candidate":cand,"selected":winner,"qualified":qualified,"scores":scores,"accepted":acc,
                        "dev_arm_costs":dev_cost,"actual_proposal_cost":tally([first])})
    else:
        q=load("development-freeze.json")
        assert q["qualified"] and o["freeze_sha256"]==dd(HERE/"development-freeze.json")
        assert not {c["ticket"] for c in cases}&{c["ticket"] for c in load("development.json")}
        assert not {c["request"] for c in cases}&{c["request"] for c in load("development.json")}
        arms={arm_orig:base,arm_chosen:q["selected"]};assert len(set(arms.values()))==2
        folds={};cursor=0;per=[];families=defaultdict(list)
        for i,c in enumerate(cases):
            pair={}
            for arm in arms if i%2==0 else reversed(arms):
                first=actual[cursor]; cursor+=1;prefix=None
                for a in range(1 if pass_edit(first) else 2):
                    r=first if a==0 else actual[cursor]
                    assert r["ticket"]==c["ticket"] and r["instruction"]==arms[arm] and r["role"]==arm and r["attempt"]==a
                    audit_native(r,n,idx["edit"],edit_prompt(arms[arm],brief(c),prefix),"edit_cap",cfg)
                    content=bytes.fromhex(r["raw_hex"]);prefix=content
                    assert r["semantic"]==verdict(content,c)
                    if a:cursor+=1
                pair[arm]={"first":pass_edit(first),"repaired":pass_edit(r),"first_snapshot":first["semantic"],"last_snapshot":r["semantic"]}
            delta={k:int(pair[arm_chosen][k])-int(pair[arm_orig][k]) for k in ("first","repaired")}
            families[c["family"]].append(delta);per.append({"ticket":c["ticket"],**pair,"delta":delta})
        assert cursor==len(actual) and len(families)==4 and all(len(v)==2 for v in families.values())
        lo_hi={}
        for k in ("first","repaired"):
            res=[sum(d[k] for name in order for d in families[name])/len(cases)
                 for order in itertools.product(families,repeat=len(families))]
            res.sort();lo_hi[k]=[res[math.floor(.025*(len(res)-1))],res[math.ceil(.975*(len(res)-1))]]
        costs={a:tally(r for r in actual if r["role"]==a) for a in arms}
        total_selected=costs[arm_chosen]+tally(q["attempts"])
        table={a:{k:sum(z[a][k] for z in per) for k in ("first","repaired")} for a in arms}
        cost_per={a:(costs[a]["wall_ns"]/table[a]["repaired"] if table[a]["repaired"] else None) for a in arms}
        delivered=table[arm_chosen]["repaired"]
        summary.update({"pairs":per,"accepts":table,"family_empirical_resample_interval":lo_hi,"family_resamples":4**4,
             "cost_by_arm":costs,"optimization_cost":tally(q["attempts"]),"selected_total_with_optimization":total_selected,
             "inference_wall_ns_per_final_accept":cost_per,
             "selected_inference_wall_ns_per_final_accept_with_optimization":total_selected["wall_ns"]/delivered if delivered else None})
    return summary

def main():
    p=argparse.ArgumentParser();p.add_argument("model",type=Path);p.add_argument("receipt",type=Path)
    p.add_argument("--native-site",required=True);a=p.parse_args();sys.path.append(a.native_site)
    data=json.loads(a.receipt.read_bytes());p=load("protocol.json");cfg=p["runtime"]
    assert dd(a.model)==cfg["model_sha256"] and identity()==data["identity"]==load("runtime-lock.json")
    n=Native(a.model,cfg);assert n.inv==data["tokenizer"]
    regex={k:build_regex_from_schema(dumps(s)) for k,s in SCHEMAS.items()}
    assert regex==data["regex"]
    idx={k:Index(s,n.vocab) for k,s in regex.items()}
    summary=analyze(data,n,idx,p)
    refused=[]
    for j in range(5):
        bad=deepcopy(data);x=bad["attempts"][0]
        if j==0:bad["attempts"].pop()
        if j==1:x["input_ids"].pop()
        if j==2:x["trace"][0][3]+=1
        if j==3:x["wall_ns"]=0
        if j==4:x["raw_hex"]="00"
        try:analyze(bad,n,idx,p)
        except (AssertionError,IndexError,ValueError):refused.append(j)
    assert len(refused)==5
    summary["ledger_mutations_refused"]=refused
    summary["receipt_sha256"]=hashlib.sha256(a.receipt.read_bytes()).hexdigest()
    print(json.dumps(summary,indent=2,sort_keys=True))
if __name__=="__main__":main()
