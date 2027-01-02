"""Reconstruct every actual allowed-token path and graph verdict, without inference."""
import argparse,hashlib,json,sys
from collections import Counter
from copy import deepcopy
from pathlib import Path
from outlines_core import Index
from judge import read_reply,verdict
from runner import ARMS,Native,digest,identity,load,prompt
from schemas import patterns,sources

def present(c,idx,ids,eos):
    s=idx.get_initial_state()
    for t in ids:
        if t not in idx.get_allowed_tokens(s):return False
        s=idx.get_next_state(s,t)
        assert s is not None
    return idx.is_final_state(s) and eos in idx.get_allowed_tokens(s)

def validate(observed,cfg,n,identity_lock,regex,schemas):
    cases=load(observed["phase"]+".json")
    assert observed["identity"]==identity_lock==load("runtime-lock.json")
    assert n.inv==observed["tokenizer"] and observed["indexed_ordinary_ids"]==n.tokens_in_index
    assert n.eos==observed["eos"] and regex==observed["regex"] and schemas==observed["schemas"]
    assert [x["job"] for x in observed["cases"]]==[c["job"] for c in cases]
    indices={a:Index(regex[a],n.vocab) for a in ARMS}
    if observed["phase"]=="evaluation":
        q=load("qualification.json")
        assert not {c["job"] for c in q}&{c["job"] for c in cases}
        assert not {c["request"] for c in q}&{c["request"] for c in cases}
        assert Counter(c["family"] for c in cases).most_common()==[(c["family"],2) for c in cases[:4]]
    totals={a:Counter() for a in ARMS};co=[];max_control=0;equal=0
    for i,(row,c) in enumerate(zip(observed["cases"],cases,strict=True)):
        assert row["family"]==c["family"]
        requested=prompt(c);pids=n.tokenize(requested.encode(),True)
        assert n.cpp.detokenize(pids,special=True)==requested.encode()
        assert len(pids)+cfg["cap"]<=cfg["context"]
        assert set(row["controls"])=={"known","shape","binding","scope","order"}
        for label,control in row["controls"].items():
            raw=bytes.fromhex(control["raw_hex"]);ts=control["tokens"]
            assert n.tokenize(raw)==ts and n.byte_sequence(ts)==raw
            assert verdict(raw,c)==control["judge"] and control["judge"]["ok"]==(label=="known")
            if label=="order":assert control["judge"]["after"]==row["controls"]["known"]["judge"]["after"]
            r={a:present(c,indices[a],ts,n.eos) for a in ARMS}
            assert r==control["grammar"] and all(v==(label!="shape") for v in r.values())
            if label=="known":
                max_control=max(max_control,len(ts)+1)
                assert len(ts)+1<=cfg["cap"]
                assert n.cpp.detokenize(pids+ts,special=True)==requested.encode()+raw
        assert tuple(x["arm"] for x in row["runs"])==(ARMS if i%2==0 else ARMS[::-1])
        pair={}
        for x in row["runs"]:
            a=x["arm"];m=indices[a]; s=m.get_initial_state()
            assert x["prompt"]==requested and x["input_ids"]==pids
            ids=x["output_ids"]; stop=x["stop"]; full=ids+([stop] if stop is not None else [])
            assert len(full)<=cfg["cap"] and len(x["trace"])==len(full)
            assert x["wall_ns"]>=x["decode_ns"]+x["prefill_ns"]+x["constraint_ns"]>0 and x["cpu_ns"]>0
            k=0
            for token,trace in zip(full,x["trace"],strict=True):
                state,unmasked,chosen,length,nxt=trace
                allowed=m.get_allowed_tokens(s)
                assert state==s and length==len(allowed) and chosen==token and token in allowed
                assert 0<=unmasked<len(n.pieces) and unmasked not in n.free_skip
                assert (chosen==unmasked)==(unmasked in allowed)
                k+=chosen!=unmasked
                if token==n.eos:assert m.is_final_state(s) and nxt is None
                else:
                    assert nxt==m.get_next_state(s,token) and nxt is not None
                    s=nxt
            if stop is not None:assert stop==n.eos
            elif x["status"]=="cap":assert len(ids)==cfg["cap"]
            else:assert not m.get_allowed_tokens(s)
            raw=bytes.fromhex(x["raw_hex"]);assert n.cpp.detokenize(ids,special=False)==n.byte_sequence(ids)==raw
            judge=verdict(raw,c);gram=stop is not None and present(c,m,ids,n.eos)
            assert judge==x["judge"] and gram==x["grammar"] and x["accepted"]==(gram and judge["ok"])
            wire=read_reply(raw)
            pair[a]={"accepted":x["accepted"],"parsed":wire is not None,"grammar":gram,"raw_hex":x["raw_hex"],
                "defects":judge["defects"],"reader_projection":wire,"changed":judge.get("changed")}
            totals[a].update({"requests":1,"accepted":x["accepted"],"reader_parsed":wire is not None,"grammar_complete":gram,
               "input_positions":len(pids),"output_positions_including_stop":len(full),"raw_bytes":len(raw),
               "masked_selections":k,**{key:x[key] for key in ("wall_ns","cpu_ns","prefill_ns","decode_ns","constraint_ns","judge_ns")}})
        a,b=[pair[k] for k in ARMS]
        eq=a["raw_hex"]==b["raw_hex"];equal+=eq
        checks=None
        if a["parsed"] and b["parsed"]:
            t,u=a["reader_projection"],b["reader_projection"]
            checks={"binding_equal":t["selection"]==u["selection"],"scope_equal":
              (t["job"],t["update"]["edge"],a["changed"])==(u["job"],u["update"]["edge"],b["changed"]),
              "ordered_effects_equal":t["update"]["events"]==u["update"]["events"]}
        co.append({"job":c["job"],"family":c["family"],"delta":int(a["accepted"])-int(b["accepted"]),
                   "raw_equal":eq,"field_agreement":checks,
                   **{k:{m:v for m,v in pair[k].items() if m not in ("reader_projection","raw_hex")} for k in ARMS}})
    joint=sum(all(row[a]["accepted"] for a in ARMS) for row in co)
    return {"case_count":len(cases),"joint_accepts":joint,"qualified":joint>=2 if observed["phase"]=="qualification" else None,
       "raw_equal_pairs":equal,"regex_equal":len(set(regex.values()))==1,"pairs":co,
       "costs":totals,"setup_ns":observed["setup_ns"],"compile_ns":observed["compile_ns"],"max_known_positions_with_stop":max_control,
       "inference_wall_ns_per_accept":{a:totals[a]["wall_ns"]/totals[a]["accepted"] if totals[a]["accepted"] else None for a in ARMS}}

def main():
    p=argparse.ArgumentParser();p.add_argument("model",type=Path);p.add_argument("receipt",type=Path)
    p.add_argument("--native-site",required=True); a=p.parse_args();sys.path.append(a.native_site)
    observed=json.loads(a.receipt.read_bytes());cfg=load("protocol.json")["runtime"]
    assert digest(a.model)==cfg["model_sha256"]
    n=Native(a.model,cfg); ident=identity(); src=sources();regex=patterns(src); schemas={k:v.schema for k,v in src.items()}
    def scan(o):return validate(o,cfg,n,ident,regex,schemas)
    report=scan(observed);report["receipt_sha256"]=hashlib.sha256(a.receipt.read_bytes()).hexdigest()
    def mut(i,copy):
        x=copy["cases"][0]["runs"][0]
        if i==0:x["input_ids"].pop()
        if i==1:x["trace"][0][3]+=1
        if i==2:x["judge"]["defects"].append("invented")
        if i==3:x["raw_hex"]="00"
        if i==4:x["wall_ns"]=0
        if i==5:copy["cases"].pop()
    rejected=[]
    for i in range(6):
        o=deepcopy(observed);mut(i,o)
        try:scan(o)
        except AssertionError:rejected.append(i)
    assert len(rejected)==6
    report["altered_ledger_controls_refused"]=rejected
    print(json.dumps(report,indent=2,sort_keys=True))
if __name__=="__main__":main()
