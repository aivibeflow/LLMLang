"""Verify exact three source identities and published obligation-to-run mapping."""
import json, re, sys
from collections import Counter
from pathlib import Path
HERE=Path(__file__).resolve().parent
CFG=json.loads((HERE/'subjects.json').read_bytes())
def compact(s):return re.sub(r"\s+","",s)
def check(raw,published):
    for name,r in raw["cases"].items():
        ids=r["identities"];fn=r["stored"]["function"]["row"]
        text=fn["canonical_body"].replace("Record_"+ids["snapshot"],"record::pob028_copy::Snapshot")
        assert compact(text)==compact(CFG["source"][name])
        rules=r["stored"]["rules"];assert len(rules)==1
        rule=rules[0];assert rule["predicate"]["expression"]==CFG["clause"]
        revision=r["request"]["expected_revision"]
        assert revision==r["preview"]["response"]["revision"]
        formal=r["preview"]["response"]["report"]["report"]
        for row in formal.get("record_result_checks",[]):
            assert row["rule_hash"]==rule["ruleHash"]
            if row["kind"]=="public_refinement":assert row["interface_hash"]==ids["advance_api"]
        if name!="reference":
            assert r["publication"]["error"] and r["publication"]["response"]["code"]=="VerificationFailed"
            continue
        assert not r["publication"]["error"] and r["publication"]["response"]["revision"]==revision
        obligations={a["obligationHash"]:a for a in published["obligations"]}
        roles={a["kind"] for a in obligations.values()}
        assert roles=={"body_conformance","public_refinement"} and len(obligations)==2
        assert all(a["callerImplHash"]==ids["advance"] for a in obligations.values())
        assert {a["publicContractHash"] for a in obligations.values() if a["kind"]=="public_refinement"}=={ids["invariant"]}
        runs=published["runs"]; assert len(runs)==len({rec["runId"] for rec in runs})==4
        assert all(v["status"]=="VERIFIED" and len(v["toolchainDigest"])==64 and 'certificate' not in v for v in runs)
        assert Counter(v["obligationHash"] for v in runs)=={v:2 for v in obligations}
        assert set(r["preview"]["response"]["run_ids"]) < {rec["runId"] for rec in runs}
    return {"bodies":3,"exact_receipt_roles":sorted(roles),"verified_run_rows":len(runs),"certificate_rows":0}
if __name__=="__main__":
    print(json.dumps(check(*(json.loads(Path(a).read_bytes()) for a in sys.argv[1:3])),sort_keys=True))
