"""Check the public projection; the amended independent raw audit remains separate."""
from pathlib import Path
import json
H=Path(__file__).resolve().parent
public=json.loads((H/"corrected-sanitized-receipts.json").read_bytes())
pure=json.loads((H/"explicit-exit-regression.json").read_bytes())
assert public["qualified_dev_controls"] and public["heldout_runs"]==public["model_calls"]==0
cases={
"balance-release-success-marker":({"T-0010-01","T-0010-02","T-0010-06","balance-leading-zeroes"}, "extra-success-event",0),
"balance-release-refusal-marker":({"T-0010-03","T-0010-05"}, "extra-refusal-event",1)}
expected=[(n,a) for n in cases for a in ("baseline","positive","body-only","contract-only")]
assert [(x["release_id"],x["control"]) for x in public["records"]]==expected
witness={}
for r in public["records"]:
    case,stage=r["release_id"],r["control"]
    c,id,exit=cases[case]; s=r["audit"]
    assert s["passed"] and s["process_cases"]==14 and len(r["proof_checks"])==4
    assert all(x["body"]==x["refinement"]=="verified" for x in r["proof_checks"])
    if stage in {"baseline","positive"}:
        assert r["process_status"]=="PASSED" and r["formal_status"]=="PARTIALLY_VERIFIED"
        assert len(r["native_results"])==s["native_cases"]==15
        assert all(z["match"] for z in r["native_results"])
        extra,=(z for z in r["native_results"] if z["id"]==id)
        assert extra["exit"]==exit and not extra["stderr"]
        witness[case+"/"+stage]={"id":id,"exit":exit}
        if stage=="positive":
            assert r["commit_ok"] and len(s["candidate_snapshot"])==64
    else:
        assert r["ordinary_commit_code"]=="VerificationFailed" and not r["commit_ok"] and r["catalog_unchanged_after_refusal"]
        assert set(s["refused_process_cases"])==c and not r["native_results"]
assert pure=={"positive_explicit_status":4,"incorrect_exit_rejected":4,"incorrect_stdout_rejected":4,
              "incorrect_stderr_rejected":4,"model_calls":0,"heldout_runs":0}
assert len(public["corrected_private_ledger_sha256"])==64 and public["corrected_private_ledger_sha256"]!=public["original_failed_private_ledger_sha256"]
print(json.dumps({"scope":"corrected dev ordinary controls, not model or heldout",
 "rows_checked":len(expected),"native_executions":sum(r["audit"]["native_cases"] for r in public["records"]),
 "one_unit_refusals":4,"extra_native_exit_results":witness,"qualified_dev_controls":True,"model_calls":0,"heldout_runs":0},
 indent=2,sort_keys=True))
