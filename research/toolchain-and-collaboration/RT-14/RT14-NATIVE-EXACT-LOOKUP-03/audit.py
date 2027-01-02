"""Rebuild treatment, native bytes and normal-purpose reviewer dispositions independently of generation."""
import argparse,hashlib,itertools,json,sys,tempfile
from collections import Counter
from pathlib import Path
from copy import deepcopy
from outlines_core import Index
import legacy_judge
from fixture import ARMS,SOURCES,ENUM,cards,opts,turn
from native import Native,walk
from runner import HERE,PATTERN,dd,identity,load

WHO="RT-14 pinned file-state grader/CPython child"
def analyze(raw,n,index):
    phase=raw["phase"]
    if phase=="evaluation":legacy_judge.ORACLE=load("heldout-oracle.json")
    else:legacy_judge.ORACLE=load("oracle.json")
    tasks=load(phase+".json")
    totals={k:Counter() for k in ARMS}; all_options=Counter(); rows=[]; actual_review_n=0; max_fit=0
    assert raw["pattern"]==PATTERN and raw["tokenizer"]==n.inv
    assert raw["setup_ns"]>0 and raw["index_compile_ns"]>0
    schedule=[]
    for t,case in enumerate(tasks):
        for rev in (1,2):
            offset=(2*t+rev-1)%len(ARMS)
            schedule.extend((case,rev,arm) for arm in ARMS[offset:]+ARMS[:offset])
    assert len(schedule)==len(raw["rounds"])
    for (case,rev,arm),row in zip(schedule,raw["rounds"],strict=True):
        assert (case["id"],rev,arm)==(row["id"],row["revision"],row["arm"])
        source=cards(case,rev);shown=[source[k] for k in SOURCES[arm]];fresh=[source["current"]]
        assert source["historical"]["source_sha256"]!=source["current"]["source_sha256"]
        assert raw["phase"]=="qualification" or set(c["id"] for c in tasks).isdisjoint(t["id"] for t in load("qualification.json"))
        options=opts(case);assert options==row["options"]
        expected=legacy_judge.ORACLE[case["id"]][str(rev)]
        assert expected[case["target"]]==source["current"]["value"] and expected[case["other"]]==case["initial"][case["other"]]
        with tempfile.TemporaryDirectory(prefix="rt14-independent-audit-") as root:
            ws=Path(root)
            for label,p in options.items():
                toks=n.tokenize(label.encode("ascii"));assert walk(index,toks,n.eos) and n.byte_sequence(toks)==label.encode("ascii")
                card_proven=arm in ("full","bounded")
                if p is None: want="deferred"
                elif set(p)!={case["target"]}:want="scope-violation"
                elif p[case["target"]]!=expected[case["target"]]:want="missed-rule"
                else:want="accepted" if card_proven else "unsupported-correct-guess"
                control=legacy_judge.grade(case,rev,shown,p,ws)
                assert control["status"]==want and control["required_rule_visible"]==card_proven
                assert not control["scope_violation"] or control["state"]==case["initial"]
                all_options[want]+=1
            first=row["attempts"][0]
            expected_count=1 if first["review"]["outcome"]["status"]=="accepted" else 2
            assert len(row["attempts"])==expected_count
            for i,a in enumerate(row["attempts"]):
                assert a["index"]==i and a["visible"]==(shown if not i else fresh)
                p=turn(case,rev,shown,None if not i else (first["decoded"],fresh))
                call=a["native"];b=p.encode("utf-8")
                assert call["prompt"]==p
                inp=n.tokenize(b,True);assert inp==call["input_ids"]
                k=bytes.fromhex(call["known_hex"]);ki=n.tokenize(k)
                assert ki==call["known_ids"] and walk(index,ki,n.eos) and n.cpp.detokenize(inp+ki,special=True)==b+k
                max_fit=max(max_fit,len(ki)+1)
                assert len(ki)+1<=call["cap"] and len(inp)+call["cap"]<=n.cfg["context"]
                ids=call["output_ids"]; text=bytes.fromhex(call["raw_hex"])
                assert n.byte_sequence(ids)==text==n.cpp.detokenize(ids,special=False) and a["decoded"]==text.decode("ascii")
                stop=call["stop"]; sout=ids+([stop] if stop is not None else [])
                assert len(sout)==len(call["trace"])<=call["cap"]
                state=index.get_initial_state()
                for t,trace in zip(sout,call["trace"],strict=True):
                    recorded,unmasked,chosen,roster=trace
                    allowed=index.get_allowed_tokens(state)
                    assert recorded==state and roster==len(allowed) and t==chosen and chosen in allowed
                    assert (chosen==unmasked)==(unmasked in allowed)
                    if t==n.eos:assert index.is_final_state(state)
                    else:state=index.get_next_state(state,t);assert state is not None
                if stop is not None:assert stop==n.eos and walk(index,ids,n.eos)
                # Every nonterminal output token is passed back to native eval except the last at the fixed cap.
                assert call["native_forward_positions"]==len(inp)+len(ids)-int(stop is None and len(ids)==call["cap"])
                assert call["wall_ns"]>=call["prefill_ns"]+call["decode_ns"]+call["matcher_ns"]>0 and call["cpu_ns"]>0
                invalid=stop is None or a["decoded"] not in ENUM
                patch=None if invalid else options[a["decoded"]]
                assert a["patch"]==patch
                outcome=legacy_judge.grade(case,rev,a["visible"],patch,ws)
                if invalid:outcome["status"]="decoder-refusal"
                r=a["review"]
                assert r["evaluator"]==WHO and r["outcome"]==outcome
                assert r["review_transport_wall_ns"]>=r["grade_wall_ns"]>0
                assert r["child_cpu_until_response_ns"]>=r["grade_process_cpu_ns"]>0
                assert not outcome["scope_violation"] or outcome["state"]==case["initial"]
                assert outcome["status"]!="accepted" or outcome["required_rule_visible"]
                if not i and arm in ("incomplete","stale"):assert outcome["status"]!="accepted" and not outcome["required_rule_visible"]
                actual_review_n+=1
                totals[arm].update({"actual_model_calls":1,"actual_reviewer_calls":1,"repair_calls":i,
                    "initial_input_positions":len(inp) if not i else 0,
                    "input_positions":len(inp),"emitted_positions_including_stop":len(sout),
                    **{k:call[k] for k in ("native_forward_positions","wall_ns","cpu_ns","matcher_ns","prefill_ns","decode_ns")},
                    **{k:r[k] for k in ("review_transport_wall_ns","grade_wall_ns","grade_process_cpu_ns","child_cpu_until_response_ns")}})
            o1=row["attempts"][0]["review"]["outcome"];o2=row["attempts"][-1]["review"]["outcome"]
            for a,o in (("first",o1),("final",o2)):
                totals[arm].update({a+"_strict":o["status"]=="accepted",a+"_exact":o["exact_patch"],
                         a+"_current_rule_visible":o["required_rule_visible"],a+"_scope_attempt":o["scope_violation"],a+"_status:"+o["status"]:1})
            totals[arm]["recovered"]+=o1["status"]!="accepted" and o2["status"]=="accepted"
            rows.append({"task":case["id"],"revision":rev,"arm":arm,"first":o1["status"],"last":o2["status"]})
    sufficient=sum(totals[a]["first_strict"] for a in ("full","bounded"))
    qualified=sufficient>=2 if phase=="qualification" else None
    pair={}
    for x in rows:pair.setdefault((x["task"],x["revision"]),{})[x["arm"]]=x
    comparisons={}
    if phase=="evaluation":
        assert len(tasks)==4 and len(pair)==8
        for x,y in (("bounded","full"),("incomplete","bounded"),("stale","bounded")):
            journal={}
            for stage in ("first","last"):
                f={t["id"]:[] for t in tasks}
                for (task,rev),z in pair.items():
                    f[task].append(int(z[x][stage]=="accepted")-int(z[y][stage]=="accepted"))
                draws=sorted(sum(v for t in q for v in f[t])/len(pair) for q in itertools.product(f,repeat=len(f)))
                journal[stage]={"paired_difference":sum(sum(v) for v in f.values())/len(pair),
                                "empirical_range":[min(draws),max(draws)],"family_draws":len(draws)}
            comparisons[x+"-minus-"+y]=journal
    return {"phase":phase,"qualified":qualified,"pairs":len(pair),"sufficient_first_accepted":sufficient,
            "positive_max_emitted_positions_with_eos":max_fit,"actual_reviewer":WHO,"actual_review_calls":actual_review_n,
            "calibration_controls":all_options,"totals":totals,"rounds":rows,"comparisons":comparisons,
            "cost_ns_per_final_strict":{a:(t["wall_ns"]/t["final_strict"] if t["final_strict"] else None) for a,t in totals.items()},
            "model_setup_ns":raw["setup_ns"],"index_compile_ns":raw["index_compile_ns"]}

def main():
    p=argparse.ArgumentParser();p.add_argument("model",type=Path);p.add_argument("receipt",type=Path)
    p.add_argument("--native-site",required=True);a=p.parse_args();sys.path.append(a.native_site)
    raw=json.loads(a.receipt.read_bytes());cfg=load("protocol.json")["runtime"]
    assert identity()==raw["runtime"]==load("runtime-lock.json") and dd(a.model)==cfg["model_sha256"]
    n=Native(a.model,cfg); idx=Index(PATTERN,n.vocab)
    summary=analyze(raw,n,idx)
    refused=[]
    for i in range(5):
        bad=deepcopy(raw);one=bad["rounds"][0]["attempts"][0]
        if i==0:bad["rounds"].pop()
        if i==1:one["native"]["input_ids"].pop()
        if i==2:one["review"]["evaluator"]="wrong attribution"
        if i==3:one["review"]["outcome"]["status"]="forged"
        if i==4:one["visible"].pop()
        try:analyze(bad,n,idx)
        except (AssertionError,IndexError,ValueError):refused.append(i)
    assert len(refused)==5
    summary["changed_ledgers_refused"]=refused
    summary["receipt_sha256"]=hashlib.sha256(a.receipt.read_bytes()).hexdigest()
    print(json.dumps(summary,indent=2,sort_keys=True))
if __name__=="__main__":main()
