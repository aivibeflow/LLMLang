"""Compare actual ordinary receipts without confusing no-query with proof."""
import hashlib,json,re,sys
from pathlib import Path
from oracle import allrows
HERE=Path(__file__).resolve().parent
SUB=json.loads((HERE/"subjects.json").read_bytes())
PL=json.loads((HERE/"protocol.json").read_bytes())
def squash(x):return re.sub(r"\s+","",x)
def verify(raw):
    assert raw["tree"]==PL["common_draft_tree"] and raw["binary"]==PL["binary_sha256"] and raw["z3"]==PL["z3_sha256"]
    out=[]; canonical=None
    for r in raw["cases"]:
        label=r["case"]
        qs=[q for s in r["solver_wire"] for q in s.split("(reset)\n")
            if "(check-sat)" in q]
        streams=[re.sub(r"^\(set-option :timeout \d+\)\n","",q).split("(check-sat)\n",1)[0] for q in qs]
        if "authoring" in r:
            out.append({"case":label,"authoring":r["authoring"]["response"].get("code"),
                        "queries":len(qs),"boogie_assertion_inputs":len(r["boogie_inputs"])})
            continue
        ids=r["identities"]
        body=r["function"]["canonical_body"].replace("Record_"+ids["out"],"record::pob025_ladder::Out")
        assert squash(body)==squash(SUB["body"])
        assert r["rule"]["predicate"]["expression"]==SUB["claim"]
        assert r["function"]["provided_contract_hash"]==r["interface"]["public_contract_hash"]==ids["rule"]
        rep=r["verify"]["response"]["report"]["report"]
        proof=rep.get("record_result_checks") or []
        refusals=rep.get("unsupported") or []
        assert all(x["implementation_hash"]==ids["probe"] and x["contract_hash"]==ids["rule"] for x in proof+refusals)
        assert all(x["rule_hash"]==r["rule"]["ruleHash"] and x["struct_impl_hash"]==ids["out"] for x in proof)
        if label in ("u8_only","add_unsigned") and proof:
            assert rep["state_solver"]["name"]=="Z3"
            assert {r["kind"] for r in proof}=={"body_conformance","public_refinement"}
            assert streams and all("(define-fun record_actual_0 () Int 0)" in q and
                                   "(define-fun record_expected_0 () Int 0)" in q and
                                   "(define-fun record_actual_1 () Int record_input_0)" in q and
                                   "(define-fun record_expected_1 () Int record_input_0)" in q for q in streams)
            assert all(("(declare-const record_input_1 Int)" in q)==(label=="add_unsigned") for q in streams)
        if label in ("add_signed","add_slice") and rep["status"]=="UNSUPPORTED":
            assert not proof and not qs and not r["boogie_inputs"]
            assert {r["kind"] for r in refusals}=={"body_conformance","public_refinement"}
        assert r["verify"]["response"]["cache_stats"]["direct_z3_checks_started"]==len(qs)
        out.append({"case":label,"authoring":"accepted","canonical_length":len(body.encode()),
                    "status":rep["status"],"record_roles":{x["kind"]:x["status"] for x in proof},
                    "unsupported_roles":{x["kind"]:x["reason"] for x in refusals},
                    "queries":len(qs),"boogie_assertion_inputs":len(r["boogie_inputs"]),
                    "wire_sha256":sorted({hashlib.sha256(q.encode()).hexdigest() for q in streams})})
    return {"cases":out,"original_live_rerun":False,
            "tree":raw["tree"],"original_rows":len(allrows())}
if __name__=="__main__":
    rr=[verify(json.loads(Path(f).read_bytes())) for f in sys.argv[1:]]
    assert rr[0]==rr[1]
    print(json.dumps(rr[0],sort_keys=True))
