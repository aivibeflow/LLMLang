"""Assess original POB-028 comparability and postcondition query shape."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import re
import subprocess
from pathlib import Path
from oracle import each
HERE=Path(__file__).resolve().parent
CFG=json.loads((HERE/'subjects.json').read_bytes())
SYMBOLS={"target":"record_input_0","other":"record_input_1"}
def terms(s):
    tokens=iter(re.findall(r"\(|\)|[^\s()]+",s))
    def one(tok):
        if tok!="(":
            assert tok!=")"
            return tok
        result=[]
        for t in tokens:
            if t==")":return result
            result.append(one(t))
        raise ValueError("open list")
    return [one(t) for t in tokens]
def val(m,k):
    assert k in m
    return int(m[k])
def require_shape(query, case):
    parsed=terms(query)
    i0,i1=(SYMBOLS[k] for k in ("target","other"))
    add=["+",i0,"1"]
    assert [p for p in parsed if p[0]=="declare-const"]==[
        ["declare-const",i0,"Int"],["declare-const",i1,"Int"]]
    definitions={p[1]:p[4] for p in parsed if p[0]=="define-fun"}
    assert len(definitions)==4
    desired=sorted([(add,add),(i1 if case!="frame_zero" else "0",i1)],key=repr)
    actual=sorted([(v,definitions[k.replace("_actual_","_expected_")])
                   for k,v in definitions.items() if "_actual_" in k],key=repr)
    assert actual==desired, (actual,desired)
    brown=[p[1] for p in parsed if p[0]=="assert"]
    assert brown[:2]==[["and",["<=","0",x],["<=",x,"255"]] for x in (i0,i1)]
    assert len(brown)==3 and brown[2][:1]==["not"] and brown[2][1][:1]==["and"]
    goal=brown[2][1][1:]
    assert ["and",["<=","0",i0],["<=",i0,"65535"]] in goal
    assert ["and",["<=","0",add],["<=",add,"65535"]] in goal
    for a in [k for k in definitions if "_actual_" in k]:
        assert ["=",a,a.replace("_actual_","_expected_")] in goal
    assert len(goal)==4,goal
    return {"shape":"two bounded inputs, widening and arithmetic ranges, two result equalities", "equality_count":2}
def wire(labels):
    blocks=[]
    for transcript in labels:
        for raw in transcript.split("(reset)\n"):
            if "(check-sat)\n" not in raw:continue
            body=raw.split("(check-sat)\n",1)[0]
            body=re.sub(r"^\(set-option :timeout [0-9]+\)\n","",body).strip()+"\n"
            blocks.append(body)
    return blocks
def history(response):
    envelope=response["response"]
    possible=envelope.get("report") or envelope.get("verification") or {}
    actual=possible.get("report") or possible
    return actual, envelope.get("code")
def summarize(raw,z3):
    cases={}
    assert set(raw['cases'])==set(CFG['source'])
    for name,c in raw["cases"].items():
        if "authoring" in c:
            cases[name]={"outcome":"authoring refusal","code":c["authoring"]["response"].get("code"),
                         "diagnostics":len(c["authoring"]["response"].get("diagnostics") or [])}
            continue
        assert c["source"]==CFG["source"][name]
        verification,_=history(c["preview"])
        publication,code=history(c["publication"])
        ids=c["identities"]; fn=c["stored"]["function"]["row"]; api=c["stored"]["interface"]["row"]
        assert fn.get("provided_contract_hash",fn.get("providedContractHash"))==ids["invariant"],fn
        assert api.get("contract_hash",api.get("contractHash",api.get("public_contract_hash",api.get("publicContractHash"))))==ids["invariant"],api
        assert ids['snapshot'] in fn.get('canonical_body',fn.get('canonicalBody',''))
        query=wire(c["ledger"]["verify"]); allq=wire(c["ledger"]["combined"]); start=wire(c["ledger"]["authoring"])
        checks=verification.get("record_result_checks") or []
        statuses={x["kind"]:x["status"] for x in checks}
        assert all(x["implementation_hash"]==ids[CFG["function"]] and
                   x["contract_hash"]==ids["invariant"] and x["struct_impl_hash"]==ids["snapshot"]
                   for x in checks)
        for event in checks:
            if event['status']=='REJECTED':
                args=event['arguments'];result=event['result'];expected=event['expected']
                target=val(args,'target');other=val(args,'other')
                assert 0<=target<=255 and 1<=other<=255 and name=='frame_zero'
                assert val(result,'target_after')==val(expected,'target_after')==target+1
                assert val(result,'other_after')==0 and val(expected,'other_after')==other
        fresh=set(allq)-set(start)
        diagnostic_list=verification.get('diagnostics') or []
        unknown=verification.get("unsupported") or []
        entry={"status":verification.get("status"),"commit":code or ("published" if not c['publication']['error'] else "missing_code"),
               "roles":statuses,"unsupported":len(unknown),
               "diagnostics":len(diagnostic_list),"diagnostic_codes":sorted(str(v.get('code')) for v in diagnostic_list),
               "authoring_checks":len(start),"preview_checks":len(query)-len(start),"combined_checks":len(allq)-len(start),
               "wire":{}}
        for q in sorted(fresh):
            shape=require_shape(q,name)
            s=subprocess.run([str(z3),"-in","-smt2"],text=True,input=q+"(check-sat)\n",capture_output=True,check=True,timeout=15).stdout.strip()
            assert s in ("sat","unsat","unknown"),s
            entry["wire"][sha256(q.encode()).hexdigest()]=shape|{"replay":s}
        cases[name]=entry
    return {"routes":cases,"oracle":{"benchmark":each(3),"carrier":each(256)}}
if __name__=="__main__":
    a=argparse.ArgumentParser();a.add_argument('raw',type=Path);a.add_argument('z3',type=Path);a=a.parse_args()
    print(json.dumps(summarize(json.loads(a.raw.read_bytes()),a.z3.resolve()),sort_keys=True))
