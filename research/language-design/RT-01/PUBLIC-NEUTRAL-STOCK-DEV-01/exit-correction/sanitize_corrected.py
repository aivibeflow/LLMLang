"""Publish allowlisted dev-only observations after amended independent gate passes."""
import argparse, hashlib, json, sys
from pathlib import Path
DEV={"balance-release-success-marker","balance-release-refusal-marker"}

def main():
    p=argparse.ArgumentParser()
    p.add_argument("--corrected-dev",type=Path,required=True)
    p.add_argument("--private-raw",type=Path,required=True)
    p.add_argument("--independent-summary",type=Path,required=True)
    a=p.parse_args()
    sys.path.insert(0,str(a.corrected_dev.resolve()))
    from audit_gate import PROJECTS,GATE_ORDER,wire,inspect_gate
    raw=a.private_raw.read_bytes()
    base=json.loads(a.independent_summary.read_bytes())
    assert base["qualified"] and set(PROJECTS)==DEV
    rows=[json.loads(line) for line in raw.splitlines()]
    assert [(r["case"],r["arm"]) for r in rows]==[(n,a) for n in PROJECTS for a in GATE_ORDER]
    records=[]
    for row in rows:
        s=inspect_gate(row)
        match=base["controls"][row["case"]+"/"+row["arm"]]
        assert s==match
        tools,_=wire(row)
        preview=tools["verify_workspace"][0][1]["report"]["report"]
        r=row["result"]
        events=[]
        for f in row["frames"]:
            q=json.loads(f["request_utf8"])
            if q["method"]!="tools/call":continue
            n=q["params"]["name"]
            if n not in {"open_workspace","apply_change_set","verify_workspace","commit_workspace","build_package"}:continue
            events.append({"name":n,"request_projection_sha256":f["request_sha256"],"response_projection_sha256":f["response_sha256"]})
        results=[{k:z[k] for k in ("id","exit","stdout","stderr","match")} for z in r.get("judge",[])]
        extra,=PROJECTS[row["case"]]["extra"]
        recovered=[o for o in results if o["id"]==extra["id"]]
        if recovered:
            o,=recovered
            assert o["exit"]==extra["expected_exit"] and o["match"]
        records.append({"release_id":row["case"],"control":row["arm"],"audit":s,
             "formal_status":preview["formal_status"],"process_status":preview["process_status"],
             "proof_checks":[{"body":q.get("body"),"refinement":q.get("refinement")} for q in preview["checks"]],
             "ordinary_case_ids":sorted(q["case"]["id"] for q in preview["process_cases"]),
             "original_snapshot":r["snapshot_before"],"commit_ok":r.get("commit_ok"),
             "ordinary_commit_code":r.get("commit_code"),"catalog_unchanged_after_refusal":r.get("catalog_unchanged"),
             "native_artifact_sha256":r.get("artifact_sha256"),"native_results":results,"wire_commitments":events})
    print(json.dumps({"scope":"corrected ordinary dev controls only","record_count":len(records),
      "original_failed_private_ledger_sha256":"7d7355a2884ac293a59435fe8769b9bf62ef9000f97bc8096c8ec7e796a391a1",
      "corrected_private_ledger_sha256":hashlib.sha256(raw).hexdigest(),
      "qualified_dev_controls":True,"heldout_runs":0,"model_calls":0,"records":records},sort_keys=True,indent=2))
if __name__=="__main__":main()
