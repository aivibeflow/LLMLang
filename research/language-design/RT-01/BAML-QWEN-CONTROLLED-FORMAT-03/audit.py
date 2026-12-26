"""Replay parser projections on preserved bytes and independently reconstruct route accounting."""
from collections import Counter
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys
from runner import compare, make_prompt, control_prefix, load, checked_control
from judge import reference

ARMS=("baml","strict")
FIELDS=("binding_changed","scope_changed","effects_changed","ticket_changed")
def strip_times(pair):
    out=deepcopy(pair)
    for row in out["clients"].values():
        for k in ("parser_ns","judge_ns"): assert type(row.pop(k)) is int
    return out
def was_accepted(attempt,arm):
    return (attempt["inference"]["stop_id"] is not None and
            attempt["pair"]["clients"][arm]["semantic"]["accepted"])
def absorb(budget,attempt):
    inf=attempt["inference"]
    budget.update({"calls":1,"retries":attempt["index"],"input_positions":len(inf["input_ids"]),
         "output_positions_including_stop":len(inf["output_ids"])+(inf["stop_id"] is not None),
         "reply_bytes":len(bytes.fromhex(attempt["reply_hex"])),"prefill_reply_bytes":len(bytes.fromhex(attempt["prefix_hex"])),
         "emitted_suffix_bytes":len(bytes.fromhex(attempt["emitted_suffix_hex"])),
         "reply_prefix_input_positions":len(attempt["known_fit"][0]["prefix_token_ids"]),"inference_wall_ns":inf["wall_ns"],
         "process_cpu_ns":inf["cpu_ns"]})
def inf_shape(inf,known):
    t=known["prefix_token_ids"]
    return bool(t) and inf["input_ids"][-len(t):]==t

def scan(raw):
    phase=raw["phase"]; cases=load(phase+".json"); cfg=load("protocol.json")["runtime"]
    assert raw["identity"]==load("runtime-lock.json") and raw["tokenizer"]==cfg["tokenizer"]
    assert [row["id"] for row in raw["rows"]]==[case["id"] for case in cases]
    q=load("qualification.json")
    if phase=="evaluation":
        assert not {c["id"] for c in cases}&{c["id"] for c in q}
        assert not {c["brief"] for c in cases}&{c["brief"] for c in q}
        assert all(v==1 for v in Counter((c["family"],c["format"]) for c in cases).values())
        assert len({c["family"] for c in cases})==4
    shared=Counter(); costs={a:Counter() for a in ARMS}; first=Counter(); final=Counter()
    observed=Counter(); per_case=[]; max_known=0; all_parse=Counter(); phase_strata={"bare":Counter(),"fenced":Counter()}
    for case,row in zip(cases,raw["rows"],strict=True):
        assert row["judge_controls"]==checked_control(case)
        one=row["attempts"][0]; prev=None
        assert len(row["attempts"])==(2 if phase=="evaluation" and not all(was_accepted(one,a) for a in ARMS) else 1)
        record={"id":case["id"],"requested":case["format"],"family":case["family"],"first":{},"final":{}}
        for i,at in enumerate(row["attempts"]):
            assert at["index"]==i and at["prompt"]==make_prompt(case,i,prev)
            text=bytes.fromhex(at["reply_hex"])
            prefix=bytes.fromhex(at["prefix_hex"]); emitted=bytes.fromhex(at["emitted_suffix_hex"])
            assert prefix==control_prefix(case,i).encode("ascii") and text==prefix+emitted
            assert inf_shape(at["inference"],at["known_fit"][0])
            assert strip_times(at["pair"])==strip_times(compare(text,case))
            inf=at["inference"]
            assert all(type(t) is int and 0<=t<cfg["tokenizer"]["vocab_size"] for t in inf["input_ids"]+inf["output_ids"])
            assert inf["stop_id"] is None or inf["stop_id"] in cfg["tokenizer"]["stop_ids"]
            assert len(inf["output_ids"])+(inf["stop_id"] is not None)<=cfg["cap"]
            assert len(inf["input_ids"])+cfg["cap"]<=cfg["context"]
            assert inf["wall_ns"]>=inf["prefill_ns"]+inf["decode_ns"]>0 and inf["cpu_ns"]>0
            for fit in at["known_fit"]:
                assert fit["includes_stop_count"]==len(fit["token_ids"])+1<=cfg["cap"]
                max_known=max(max_known,fit["includes_stop_count"])
            pair=at["pair"]; observed["witness:"+pair["witness"]["form"]]+=1
            observed["witness-normalized-semantically-accepted"]+=pair["witness_semantic"]["accepted"] and inf["stop_id"] is not None
            if pair["cross_client_delta"] is not None:
                observed["both-project"]+=1
                for k in FIELDS: observed["cross-client:"+k]+=pair["cross_client_delta"][k]
            for arm in ARMS:
                entry=pair["clients"][arm]
                all_parse[arm+":"+(entry["parse"]["reason"] or "parsed")]+=1
                if entry["witness_delta"] is not None:
                    observed[arm+":compared-to-witness"]+=1
                    for k in FIELDS: observed[arm+":witness:"+k]+=entry["witness_delta"][k]
                elif entry["parse"]["value"] is not None:
                    observed[arm+":parsed-no-witness"]+=1
            absorb(shared,at)
            prev=text
        for arm in ARMS:
            okfirst=was_accepted(one,arm)
            first[arm]+=okfirst; phase_strata[case["format"]][arm+"_first"]+=okfirst
            record["first"][arm]=(one["pair"]["clients"][arm]["semantic"]["violations"] or ["generation-cap"]) if not okfirst else []
            route=row["attempts"][:1] if okfirst else row["attempts"]
            okfinal=any(was_accepted(at,arm) for at in route)
            final[arm]+=okfinal; phase_strata[case["format"]][arm+"_final"]+=okfinal
            for at in route:
                absorb(costs[arm],at)
                costs[arm].update({k:at["pair"]["clients"][arm][k] for k in ("parser_ns","judge_ns")})
            record["final"][arm]=(route[-1]["pair"]["clients"][arm]["semantic"]["violations"] or ["generation-cap"]) if not okfinal else []
        record["first_delta"]=int(was_accepted(one,"baml"))-int(was_accepted(one,"strict"))
        record["final_delta"]=int(not record["final"]["baml"])-int(not record["final"]["strict"])
        per_case.append(record)
    genuine_bare_joint=any(case["format"]=="bare" and row["attempts"][0]["pair"]["witness"]["form"]=="strict-object" and all(was_accepted(row["attempts"][0],a) for a in ARMS) for case,row in zip(cases,raw["rows"],strict=True))
    genuine_fenced_baml=any(case["format"]=="fenced" and row["attempts"][0]["pair"]["witness"]["form"]=="one-exact-json-fence" and was_accepted(row["attempts"][0],"baml") and not was_accepted(row["attempts"][0],"strict") for case,row in zip(cases,raw["rows"],strict=True))
    qualified=(genuine_bare_joint and genuine_fenced_baml) if phase=="qualification" else None
    per_accept={arm:{k:(v/final[arm] if final[arm] else None) for k,v in data.items()} for arm,data in costs.items()}
    return {"cases":len(cases),"qualified":qualified,"first":first,"final":final,"paired_cases":per_case,
            "requested_format_strata":phase_strata,"parsed_or_refused":all_parse,"normalized_comparisons":observed,
            "known_max_positions_including_stop":max_known,"native_init_wall_ns":raw["init_ns"],
            "actual_shared_model":shared,"route_stop_cost":costs,"route_cost_per_accept":per_accept}

def test_ledger(raw):
    def update(i,r):
        one=r["rows"][0]["attempts"][0]
        if i==0: r["rows"].pop()
        if i==1: one["prompt"]+="invented"
        if i==2: one["pair"]["clients"]["baml"]["parse"]["value"]={"ticket":"invented"}
        if i==3: one["inference"]["wall_ns"]=0
        if i==4: one["pair"]["witness"]["form"]="invented"
        if i==5: r["rows"][0]["attempts"].append(deepcopy(one))
    refused=[]
    for i in range(6):
        changed=deepcopy(raw); update(i,changed)
        try: scan(changed)
        except AssertionError: refused.append(i)
    assert len(refused)==6
    return refused
if __name__=="__main__":
    file=Path(sys.argv[1]);raw=json.loads(file.read_bytes())
    result=scan(raw);result["receipt_sha256"]=hashlib.sha256(file.read_bytes()).hexdigest()
    result["altered_ledgers_refused"]=test_ledger(raw)
    print(json.dumps(result,indent=2,sort_keys=True))
