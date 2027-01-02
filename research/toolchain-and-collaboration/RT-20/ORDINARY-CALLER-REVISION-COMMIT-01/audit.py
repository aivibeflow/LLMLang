"""Independently reconcile archived revision, verifier and Git observations."""

import json
from pathlib import Path
import re


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = json.loads((HERE / "bodies.json").read_text())
totals = {
    "fixture_sequences": 0,
    "schema_controls": 0,
    "stale_commit_refusals": 0,
    "unverified_current_commit_refusals": 0,
    "exact_sibling_publications": 0,
    "tracked_members": 0,
}


def edge(source):
    quoted = re.findall(r'"([0-9a-f]{64})"', source["caller_body"])
    assert quoted == [source["edge"]["callee"], source["edge"]["required_contract_hash"]]
    return {
        "caller_impl_hash": source["edge"]["caller"],
        "callee_impl_hash": quoted[0],
        "required_contract_hash": quoted[1],
    }


for number in PROTOCOL["fixture_numbers"]:
    sample = json.loads((HERE / f"evidence-{number}.json").read_text())
    assert sample["fixture"] == number and sample["baseline"] == PROTOCOL["baseline"]
    assert sample["binary"] == PROTOCOL["server_sha256"]
    fixture = BODIES[str(number)]
    result = sample["results"]
    base, candidate, altered, accepted = (result[key] for key in (
        "base", "prior_candidate", "substituted_candidate", "accepted_sibling"))
    for row, role in ((base, "base_provider"), (candidate, "candidate_a_provider"),
                      (altered, "base_provider"), (accepted, "sibling_c_provider")):
        assert row["source"]["provider_body"] == fixture[role]["canonicalBody"]
        if "verification" in row:
            assert row["verification"]["status"] == "VERIFIED"
            assert row["verification"]["exact_call"] == edge(row["source"])
    assert altered["source"]["edge"]["callee"] == base["source"]["edge"]["callee"]
    assert altered["source"]["edge"]["required_contract_hash"] == candidate["source"]["edge"]["required_contract_hash"]
    assert altered["source"]["edge"]["caller"] != candidate["source"]["edge"]["caller"]
    assert result["plan_field_refusal"]["code"] == "InvalidArguments"
    assert "change_impact_plan" in result["plan_field_refusal"]["message"]
    assert altered["stale_refusal"]["code"] == "StaleRevision"
    assert altered["stale_refusal"]["message"] == "current revision is 2"
    assert altered["persisted_report_scopes"] == {"1": "VERIFIED", "2": "REJECTED"}
    failure = altered["current_refusal"]
    assert failure["code"] == "VerificationFailed"
    rejected = failure["verification"]
    assert rejected["revision"] == altered["revision"] == 2
    assert rejected["workspace_id"] == candidate["verification"]["workspace"]
    assert any(edge(altered["source"]).items() <= row.items() for row in rejected["report"]["report"]["calls"])
    guarantee, = (row for row in rejected["failures"] if row["kind"] == "provider-guarantee")
    assert guarantee["function"]["impl_hash"] == altered["source"]["edge"]["callee"]
    assert guarantee["contract"]["contract_hash"] == altered["source"]["edge"]["required_contract_hash"]
    assert guarantee["comparison_contract"]["contract_hash"] == base["source"]["edge"]["required_contract_hash"]
    assert guarantee["evidence"]["observed_outcome"]["value"] == fixture["base_provider"]["value"]
    assert accepted["verification"]["revision"] == candidate["verification"]["revision"] == 1
    assert accepted["verification"]["workspace"] != candidate["verification"]["workspace"]
    assert accepted["snapshot"] != base["snapshot"]
    assert accepted["reopened_base"] == accepted["snapshot"] and accepted["reopened_revision"] == 0
    assert accepted["git"]["head"] != base["git"]["head"]
    assert accepted["git"]["index_tree"] != base["git"]["index_tree"]
    assert accepted["git"]["status"] == base["git"]["status"] == ""
    assert base["git"]["head"] == result["unchanged_after_refusals"]["repository"]
    for role, column in (("caller", "caller_body"), ("callee", "provider_body")):
        assert accepted["git_functions"][accepted["source"]["edge"][role]] == accepted["source"][column]
    totals["tracked_members"] += len(base["git"]["files"]) + len(accepted["git"]["files"])
    for key in ("fixture_sequences", "schema_controls", "stale_commit_refusals",
                "unverified_current_commit_refusals", "exact_sibling_publications"):
        totals[key] += 1

print(json.dumps(totals, indent=2, sort_keys=True))
