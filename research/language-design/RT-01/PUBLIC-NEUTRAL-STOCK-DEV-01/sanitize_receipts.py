"""Emit only approved dev evidence. Never publish ordinary raw wire logs."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

DEV=frozenset(("balance-release-success-marker","balance-release-refusal-marker"))
def main():
    a=argparse.ArgumentParser()
    a.add_argument("--frozen-dev",type=Path,required=True)
    a.add_argument("--private-raw",type=Path,required=True)
    p=a.parse_args()
    sys.path.insert(0,str(p.frozen_dev.resolve()))
    from audit_gate import inspect_gate, wire, GATE_ORDER, PROJECTS
    assert set(PROJECTS)==DEV
    digest=lambda b:hashlib.sha256(b).hexdigest()
    raw=p.private_raw.read_bytes()
    records=[json.loads(x) for x in raw.splitlines()]
    assert [(r["case"],r["arm"]) for r in records]==[(n,a) for n in PROJECTS for a in GATE_ORDER]
    assert all(r["kind"]=="gate" and r["case"] in DEV for r in records)
    out=[]
    for r in records:
        result=r["result"]
        audited=True
        try:
            stable=inspect_gate(r)
        except AssertionError:
            audited=False
            assert r["case"]=="balance-release-refusal-marker" and r["arm"] in {"baseline","positive"}
            bad=[x for x in result.get("judge",[]) if not x["match"]]
            assert len(bad)==1 and bad[0]["id"]=="extra-refusal-event" and bad[0]["exit"]==1
            stable={"status":result["preview_status"], "process_cases":result["process_cases"],
                    "candidate_snapshot":result.get("candidate_snapshot"), "refused_process_cases":[],
                    "native_cases":len(result["judge"])}
        w,readback=wire(r)
        v=w["verify_workspace"][0][1]["report"]["report"]
        relevant=[]
        identity=json.loads(r["frames"][0]["request_utf8"]).get("method")
        assert identity=="initialize"
        for x in r["frames"]:
            q=json.loads(x["request_utf8"])
            if q["method"]!="tools/call":continue
            name=q["params"]["name"]
            if name not in {"open_workspace","apply_change_set","verify_workspace","commit_workspace","build_package"}:continue
            # Only cryptographic commitments leave the private wire ledger.
            relevant.append({"name":name,"request_projection_sha256":x["request_sha256"],"response_projection_sha256":x["response_sha256"]})
        checks=[{"body":p.get("body"),"refinement":p.get("refinement")} for p in v["checks"]]
        row={"release_id":r["case"],"control":r["arm"],"status":stable["status"],"unchanged_independent_audit_passed":audited,"formal_status":v["formal_status"],
             "proof_check_statuses":checks,"process_status":v["process_status"],"process_cases":stable["process_cases"],
             "ordinary_case_ids":sorted(z["case"]["id"] for z in v["process_cases"]),
             "candidate_snapshot":stable["candidate_snapshot"],"original_snapshot":result["snapshot_before"],
             "refused_process_cases":stable["refused_process_cases"],"commit_ok":result.get("commit_ok"),
             "ordinary_commit_code":result.get("commit_code"),"catalog_unchanged_after_refusal":result.get("catalog_unchanged"),
             "native_artifact_sha256":result.get("artifact_sha256"),"native_cases":stable["native_cases"],
             "native_results":[{k:z[k] for k in ("id","exit","stdout","stderr","match")} for z in result.get("judge",[])],"wire_commitments":relevant}
        out.append(row)
    assert sum(not r["unchanged_independent_audit_passed"] for r in out)==2
    print(json.dumps({"qualified_dev_controls":False,"records":out,"private_ledger_commitment_sha256":digest(raw),
                      "model_forward_calls":0,"heldout_runs":0},sort_keys=True,indent=2))
if __name__=="__main__":main()
