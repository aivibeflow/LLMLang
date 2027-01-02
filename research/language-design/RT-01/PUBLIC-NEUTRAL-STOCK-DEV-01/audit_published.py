"""Validate the published projections; does not replace audit_gate on private wire."""
import json
from pathlib import Path
here=Path(__file__).resolve().parent
public=json.loads((here/"sanitized-native-receipts.json").read_bytes())
known={
"balance-release-success-marker":{"T-0010-01","T-0010-02","T-0010-06","balance-leading-zeroes"},
"balance-release-refusal-marker":{"T-0010-03","T-0010-05"}}
assert not public["qualified_dev_controls"] and public["model_forward_calls"]==public["heldout_runs"]==0
assert len(public["private_ledger_commitment_sha256"])==64
expected=[(n,a) for n in known for a in ("baseline","positive","body-only","contract-only")]
assert [(r["release_id"],r["control"]) for r in public["records"]]==expected
issues=[]
for orow in public["records"]:
    name,arm=orow["release_id"],orow["control"]
    assert len(orow["proof_check_statuses"])==4 and orow["process_cases"]==14
    assert all(z["body"]==z["refinement"]=="verified" for z in orow["proof_check_statuses"])
    if arm in ("baseline","positive"):
        assert orow["process_status"]=="PASSED" and orow["formal_status"]=="PARTIALLY_VERIFIED"
        assert orow["native_cases"]==len(orow["native_results"])==15
        if arm=="positive":assert orow["commit_ok"] and len(orow["candidate_snapshot"])==64
        unexpected=[e for e in orow["native_results"] if not e["match"]]
        if name=="balance-release-refusal-marker":
            row,=unexpected
            assert row["id"]=="extra-refusal-event" and row["exit"]==1 and not row["stderr"]
            assert not orow["unchanged_independent_audit_passed"]
            wanted="insufficient funds 2 7 0\n" if arm=="baseline" else "declined funds 2 7 0\n"
            assert bytes.fromhex(row["stdout"])==wanted.encode()
            issues.append({"release":name,"control":arm,"observed_exit":1,"frozen_extra_expected_exit":0,
                           "public_process_gate":"passed","independent_gate":"refused"})
        else:
            assert not unexpected and orow["unchanged_independent_audit_passed"]
    else:
        assert orow["ordinary_commit_code"]=="VerificationFailed" and not orow["commit_ok"]
        assert orow["catalog_unchanged_after_refusal"] and not orow["native_results"]
        assert set(orow["refused_process_cases"])==known[name] and orow["unchanged_independent_audit_passed"]
summary={"scope":"Dev controls only; public projections only, no alternate auditing verdict.",
         "control_rows":len(expected),"ordinary_positive_controls_committed":2,
         "ordinary_one_unit_refusals":4,"independent_control_rows_passed":len(expected)-len(issues),
         "native_executions":sum(r["native_cases"] for r in public["records"]),"blockers":issues,
         "qualified_dev_controls":False,"model_forward_calls":0,"heldout_runs":0}
print(json.dumps(summary,sort_keys=True,indent=2))
