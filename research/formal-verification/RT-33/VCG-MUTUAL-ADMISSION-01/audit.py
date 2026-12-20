"""Reconcile exact behavior, case phases, captured queries and source request."""
import hashlib,json,re,sys
from pathlib import Path
from oracle import eval_steps,parity
D=Path(__file__).resolve().parent
S=json.loads((D/"subject.json").read_bytes())
P=json.loads((D/"protocol.json").read_bytes())
def run(path):
    d=json.loads(path.read_bytes());assert d["tree"]==P["draft_tree"] and d["binary"]==P["server_sha256"]
    assert set(d["cases"])==set(S["roster"])
    out={}
    for label,x in d["cases"].items():
        a=x["author"]; r=a["result"]; bodies=[o["canonical_body"] for o in a["request"]["operations"] if o["op"]=="put_function"]
        assert bodies==[S["bodies"][k] for k in S["roster"][label]]
        assert x["authoring_wire"]=={"boogie":[],"z3":[]}
        if label in ("mutual","stutter"):
            assert r=={"error":True,"response":{"code":"Conflict","message":"cyclic local identities: even, odd"}}
            assert x["workspace_before"]==x["workspace_after"] and x["spg_unchanged"]
            assert "preview" not in x and "commit" not in x and x["backend"]=="not reached"
            out[label]={"authoring":r["response"],"revision":[0,0],"boogie":0,"z3":0,"rank_receipt":None}
            continue
        assert not r["error"] and x["workspace_before"]["revision"]==0 and x["workspace_after"]["revision"]==1
        ids=r["response"]["identities"]
        pw=x["preview"]["response"]; pp=pw["report"]["report"]
        exact={"caller_impl_hash":ids["even"],"callee_impl_hash":ids["odd"],"required_contract_hash":ids["odd_contract"]}
        assert pp["calls"]==[exact]
        assert f'call("{ids["odd"]}", "{ids["odd_contract"]}", (n - 1))' in x["selected"]["even"]["canonical_body"]
        q,=x["after_preview"]["boogie"]
        assert x["after_commit"]["boogie"]==[q,q] and not x["after_commit"]["z3"]
        assert "ensures" in q and "call" in q
        assert len(pw["run_ids"])==5
        assert not any("terminat" in k or "rank" in k for k in pp)
        statuses=sorted((s["body"],s["refinement"]) for s in pp["checks"])
        if label=="cut":
            assert pp["status"]=="VERIFIED" and statuses==[("verified","verified")]*2
            assert not pw["failures"] and not x["commit"]["error"]
        else:
            assert pp["status"]=="REJECTED" and statuses==[("error","verified"),("verified","verified")]
            assert x["commit"]["error"] and x["commit"]["response"]["code"]=="VerificationFailed"
            assert pw["failures"][0]["evidence"]["status"]=="confirmed-source"
            assert pw["failures"][0]["evidence"]["arguments"]=={"n":0}
            assert pw["failures"][0]["evidence"]["observed_outcome"]["value"]==eval_steps("even",0,"badcut")["result"]!=parity("even",0)
        out[label]={"authoring":"accepted","revision":[0,1],"boogie":[1,1],"direct_z3":0,
                    "preview_run_rows":len(pw["run_ids"]),"status":pp["status"],"roles":statuses,
                    "ordinary_claim":exact,"boogie_sha256":hashlib.sha256(q.encode()).hexdigest(),
                    "commit":x["commit"]["response"].get("code","published"),"rank_receipt":None}
    return out
if __name__=="__main__":
    x,y=(run(Path(p)) for p in sys.argv[1:3]);assert x==y
    print(json.dumps(x,sort_keys=True))
