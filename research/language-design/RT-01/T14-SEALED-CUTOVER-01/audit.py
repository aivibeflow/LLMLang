"""Recompute T14 host outcomes independently and check exact price call receipts."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json

from case_storage import AXES, BASELINE, HERE, INVENTORY, PROTOCOL, STARTERS, private_read, restricted, sealed_roster
from oracle import model

AGGREGATE = HERE / "organizer-audit.json"
COMMITMENTS = HERE / "private-commitments.json"


def prior():
    public = json.loads((HERE.parent / "T14-POLICY-CUTOVER-01/evidence.json").read_bytes())
    assert public["direct_native_comparisons"] == 640016 and public["checkout_comparisons"] == 32
    assert public["server_sha256"] == PROTOCOL["server_sha256"]
    return public


def audit_case(case, result, base_pins, counts):
    assert case["baseline"] == BASELINE and case["parent"] == "T14"
    assert case["split"] == "held_development" and case["inventory"] == INVENTORY
    assert case["permissions"] == "organizer_only"
    assert len(case["totals"]) == 2 and all(6 < amount <= 20 for amount in case["totals"])
    current, omitted = result["selected"], result["omitted"]
    assert current == model(case, False)
    assert omitted == model(case, True)
    assert current != omitted
    counts["distinguished_policy_omissions"] += 1
    assert current["while_paused"] == {"reply": [12, 0], "events": [], "pricing_generation": None}
    assert current["drain_block"] == "drain-required"
    assert current["activated"][0] == current["activated"][1] == current["after_repeat"]
    assert current["final_reopened"][0] == current["final_reopened"][1]
    assert current["repeat"] == "already-active"
    assert current["activated"][0]["status"]["active"] == 2
    assert current["activated"][0]["status"]["paused"]
    counts["idempotent_repeated_activations"] += 1
    if case["starter"] == "interrupted_cutover":
        assert current["before_crash"] == {"exit": 61, "output": None}
        assert current["activation"] == {"exit": 62, "output": None}
        before = current["before_reopened"]
        assert before[0] == before[1] and before[0]["status"]["active"] == 1
        assert all(before[0][name] == current["frozen"][name] for name in ("orders", "stock", "journal", "events"))
        counts["precommit_exits"] += 1
        counts["postcommit_exits"] += 1
    else:
        assert current["activation"] == {"exit": 0, "output": "activated"}
        counts["clean_activations"] += 1

    prefix = current["frozen"]
    restored = current["activated"][0]
    old_orders = {row[0]: row[1:7] for row in restored["orders"]}
    assert all(old_orders[row[0]] == row[1:7] for row in prefix["orders"])
    old_journal = {key: (cmd, reply) for key, cmd, reply in restored["journal"]}
    assert all(old_journal[key] == (cmd, reply) for key, cmd, reply in prefix["journal"])
    assert prefix["events"] == restored["events"]
    assert [row["reply"]["reply"] for row in current["followup"][1:3]] == [
        current["historical_replies"][-2]["reply"], current["historical_replies"][-1]["reply"]]
    assert all(row["reply"]["pricing_generation"] is None for row in current["followup"][1:3])
    counts["historic_reply_replays"] += 2
    assert current["followup"][0]["reply"]["pricing_generation"] == 2
    counts["fresh_new_generation_quotes"] += 1
    assert current["followup"][-1]["reply"]["events"] and len(current["followup"][-1]["reply"]["events"]) == 1
    counts["post_activation_expiries"] += 1
    case_pins = result["variant_pins"]
    assert case_pins["stale"] == "ValidationFailed" and case_pins["status"] == "VERIFIED"
    assert case_pins["call"] == [{"callee_impl_hash": case_pins["provider"]["function"],
                                  "required_contract_hash": case_pins["provider"]["contract"],
                                  "caller_impl_hash": case_pins["checkout"]["function"]}]
    axis = case["axis"]
    if axis == "fee_schedule":
        assert case_pins["provider"] == base_pins["provider"] and case_pins["checkout"] != base_pins["checkout"]
        value = current["followup"][0]["reply"]["reply"][1]
        assert value - omitted["followup"][0]["reply"]["reply"][1] == case["new_spec"]["fee"]
    elif axis in ("membership_rule", "eligibility_cutoff"):
        assert case_pins["provider"] != base_pins["provider"] and case_pins["checkout"] != base_pins["checkout"]
        assert current["followup"][0]["reply"]["reply"][1] != omitted["followup"][0]["reply"]["reply"][1]
    elif axis == "policy_tag_mapping":
        assert case_pins == base_pins
        assert restored["status"]["tags"] == case["tags"] and omitted["activated"][0]["status"]["tags"] == [1, 2]
        assert {row[-1] for row in restored["orders"]} == {case["tags"][0]}
        newest = case["fresh"]["payload"][0]
        assert next(row for row in current["final_reopened"][0]["orders"] if row[0] == newest)[-1] == case["tags"][1]
    elif axis == "migration_fallback":
        assert case_pins == base_pins
        assert current["fallback"] == "old-resumed" and omitted["fallback"] == "old-paused"
        assert current["failure_reopened"][0] == current["failure_reopened"][1]
        assert current["after_old_work"]["status"]["active"] == 1 and not current["after_old_work"]["status"]["tagged"]
        assert current["old_work"]["pricing_generation"] == 1 and omitted["old_work"]["pricing_generation"] is None
        assert current["old_work"]["reply"][0] == 1 and omitted["old_work"]["reply"] == [12, 0]
        counts["old_generation_resumes_after_validation_failure"] += 1


def equivalent(receipt):
    normalized = {key: value for key, value in receipt.items()
                  if key not in ("profile", "base_artifact", "old_artifact", "cases")}
    normalized["cases"] = [{key: value for key, value in row.items() if key != "artifact"}
                           for row in receipt["cases"]]
    return normalized


def audit(root):
    archive = prior()
    records = private_read(root, "manifest.json")
    cases = [row["case"] for row in records]
    assert len(cases) == len({case["id"] for case in cases}) == 10
    assert Counter((case["axis"], case["starter"]) for case in cases) == dict.fromkeys(product(AXES, STARTERS), 1)
    ledger = sealed_roster(records)
    assert ledger == private_read(root, "frozen-commitments.json")
    first = private_read(root, "observation-first.json")
    second = private_read(root, "observation-second.json")
    assert first["profile"] == "O0_incremental" and second["profile"] == "O3_fresh"
    assert equivalent(first) == equivalent(second)
    assert first["baseline"] == BASELINE and first["server_sha256"] == PROTOCOL["server_sha256"]
    assert first["old_pins"]["provider"] == archive["old_provider"]
    assert all(first["base_pins"][key] == archive["new"][key] for key in ("provider", "checkout", "call"))
    counts = Counter()
    for case, result in zip(cases, first["cases"], strict=True):
        audit_case(case, result, first["base_pins"], counts)
    return {
        "baseline": BASELINE, "server_sha256": first["server_sha256"], "python": first["python"],
        "rustc": first["rustc"], "sqlite": first["sqlite"], "sqlite_source_id": first["sqlite_source_id"],
        "pricing_caller_status": "VERIFIED", "stale_older_pins": "ValidationFailed",
        "matching_profiles": ["O0_incremental_seed37", "O3_fresh_seed91"],
        "reference_coverage_per_profile": dict(counts), "participant_trials": 0,
        "host_scope": "controlled single-generation SQLite activation",
        "inputs_sha256": {name: sha256((HERE / name).read_bytes()).hexdigest()
                          for name in ("audit.py", "bodies.json", "case_storage.py", "check.py",
                                       "oracle.py", "policy.py", "protocol.json", "worker.py")},
    }, ledger


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=restricted)
    parser.add_argument("--emit", choices=("aggregate", "commitments"))
    args = parser.parse_args()
    prior()
    if args.private_root:
        try:
            aggregate, commitments = audit(args.private_root)
            if args.emit:
                print(json.dumps(aggregate if args.emit == "aggregate" else commitments, indent=2, sort_keys=True))
            else:
                assert aggregate == json.loads(AGGREGATE.read_bytes())
                assert commitments == json.loads(COMMITMENTS.read_bytes())
        except Exception as error:
            raise SystemExit(f"Private T14 audit failed ({type(error).__name__}). No case details were emitted.") from None
    elif args.emit:
        parser.error("private custody is required to emit")
    else:
        items = json.loads(COMMITMENTS.read_bytes())["cases"]
        assert len(items) == len({row["sha256"] for row in items}) == len({row["id"] for row in items}) == 10
        assert all(len(row["sha256"]) == 64 and len(row["id"]) == 24 for row in items)
        coverage = json.loads(AGGREGATE.read_bytes())["reference_coverage_per_profile"]
        assert coverage["distinguished_policy_omissions"] == 10
