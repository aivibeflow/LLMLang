"""Compare exact ordinary role and tool evidence across two archived sessions."""
from hashlib import sha256
import json,re,sys
from pathlib import Path
HERE=Path(__file__).resolve().parent
P=json.loads((HERE/"protocol.json").read_bytes())
B=json.loads((HERE/"subjects.json").read_bytes())
def n(s):return re.sub(r"\s+","",s)
def wiredelta(c,a,b):
    return {"boogie":len(c[b]["boogie"])-len(c[a]["boogie"]),
            "direct_z3":sum(s.count("(check-sat)") for s in c[b]["z3"])-sum(s.count("(check-sat)") for s in c[a]["z3"])}
def run(path):
    raw=json.loads(path.read_bytes())
    assert raw["binary"]==P["server_sha256"] and raw["draft_tree"]==P["draft_tree"]
    cases=raw["cases"];assert set(cases)=={"scalar","untracked","retire","keep_live"}
    assertions={}
    for name,v in cases.items():
        assert "preview" in v and "commit" in v
        identity=v["identities"];s=v["subject"];r=v["preview"]["response"];result=r["report"]["report"];pub=v["commit"]
        code=s["root"]["canonical_body"]
        if name!="scalar":
            layout=s["token"]["canonical_declaration"]
            code=code.replace("Record_"+identity["token"],"record::pob006_token::Token")
            assert layout.get("cleanup")==("dispose" if name!="untracked" else None)
        assert n(code)==n(B["scalar" if name=="scalar" else "owner"])
        assert s["root"]["provided_contract_hash"]==identity["strong"]
        would=result.get("unsupported") or []
        assert all(x["implementation_hash"]==identity["exercise"] for x in would)
        assert not result.get("native_cleanup_checks")
        statuses={x["kind"]:x["reason"] for x in would}
        if name in ("retire","keep_live"):
            cleanup,=[x for x in would if x["kind"]=="structure_cleanup"]
            assert cleanup["struct_impl_hash"]==identity["token"]
            assert set(cleanup)=={"kind","reason","implementation_hash","struct_impl_hash"}
            assert statuses["structure_cleanup"]=="the verifier cannot model implicit structure cleanup"
            assert n(s["dispose"]["canonical_body"])==n(B[name])
        preview=wiredelta(v,"before","after_preview")
        commit=wiredelta(v,"after_preview","after_commit")
        if name=="scalar":
            assert result["status"]=="VERIFIED" and not pub["error"] and pub["response"]["snapshot_id"]
            assert preview==commit=={"boogie":1,"direct_z3":0}
            q=v["after_preview"]["boogie"][0]
            assert "ensures" in q and "7" in q
        else:
            assert result["status"]=="UNSUPPORTED" and pub["error"] and pub["response"]["code"]=="VerificationFailed"
            assert preview==commit=={"boogie":0,"direct_z3":0}
            assert set(statuses)=={"body_conformance","public_refinement"}|({"structure_cleanup"} if name!="untracked" else set())
            assert not r["failures"]  # no solved semantic counterexample
            q=None
        assertions[name]={"status":result["status"],"unsupported":statuses,"preview_inputs":preview,
                           "commit_inputs":commit,"commit":pub["response"].get("code","published"),
                           "caller":identity["exercise"],"token":identity.get("token"),"disposer":identity.get("dispose"),
                           "checked_boogie_sha256":sha256(q.encode()).hexdigest() if q else None}
    good,bad=(assertions[x] for x in ("retire","keep_live"))
    assert good["caller"]==bad["caller"] and good["token"]==bad["token"] and good["disposer"]!=bad["disposer"]
    return {"summary":assertions,"original_live_rerun":False,"runtime_execution":False}
if __name__=="__main__":
    x,y=map(lambda p:run(Path(p)),sys.argv[1:3])
    assert x==y,(x,y)
    print(json.dumps(x,sort_keys=True))
