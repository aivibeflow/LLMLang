"""Check private recovery reads against independent T12 commit histories."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
import runpy

from case_storage import AXES, BASELINE, CUTS, HERE, INVENTORY, PROTOCOL, private_read, restricted, sealed_roster
from oracle import model

AGGREGATE = HERE / "organizer-audit.json"
COMMITMENTS = HERE / "private-commitments.json"


def ancestry():
    public = json.loads((HERE.parent / "T12-DURABLE-EXPIRY-01/evidence.json").read_bytes())
    previous = json.loads((HERE.parent / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
    assert set(public["positions"].values()) == {21}
    assert sum(public["positions"].values()) == 126
    assert previous["stocks"] == [0, 1, 2, 3]
    assert previous["server_sha256"] == PROTOCOL["server_sha256"]
    return previous


def audit_case(case, domain, counts):
    assert case["baseline"] == BASELINE and case["parent"] == "T12"
    assert case["split"] == "held_development" and case["permissions"] == "organizer_only"
    assert case["inventory"] == INVENTORY and case["cut"] in CUTS
    assert len(case["totals"]) == 2 and all(4 < stock <= 20 for stock in case["totals"])
    assert all(0 <= event["tick"] <= 1000 for event in case["prefix"] + [case["target"], *case["followup"]])
    wanted, omitted = model(case, domain, False), model(case, domain, True)
    axis = case["axis"]
    for observation in (wanted, omitted):
        pre = observation["prefix"]["state"]
        restored = observation["recovery"][0]["state"]
        finished = observation["retry_after"][0]["state"]
        assert observation["recovery"][0] == observation["recovery"][1]
        assert observation["retry_after"][0] == observation["retry_after"][1]
        assert observation["crash"]["output"] is None and observation["crash"]["trace"]["reached_fault"] == case["cut"]
        assert len(observation["crash"]["trace"]["native_effects"]) == (2 if axis == "acknowledgment" else 3)
        assert observation["retry"]["output"]["reply"] == [7, 0]
        if case["cut"] == "before_commit":
            assert restored == pre
            assert observation["retry"]["trace"]["native_effects"] == observation["crash"]["trace"]["native_effects"]
        else:
            assert restored["head"] == pre["head"] + 1 and restored["tick"] == case["target"]["tick"]
            assert observation["retry"]["trace"]["native_effects"] == []
            assert observation["retry"]["output"]["events"] == []
            assert all(restored[key] == finished[key] for key in ("orders", "stock", "journal", "history"))
        assert len(finished["history"]) == (1 if axis == "acknowledgment" else 2)
        history = observation["final"]["state"]["history"]
        assert len(history) == 2 and len({row[2] for row in history}) == 2
        first_sequence = history[0][0]
        assert [row[0] for row in history] == [first_sequence, first_sequence + 1]
        assert observation["final"]["state"]["stock"] == [case["totals"][0], 0, 0, case["totals"][1], 0, 0]

    if axis == "acknowledgment":
        initial_receipt = wanted["retry"]["output"]["receipt"]
        correct = wanted["tail"][-1]["call"]["output"]["receipt"]
        fault = omitted["tail"][-1]["call"]["output"]["receipt"]
        assert correct == initial_receipt and correct[0] < fault[0] and correct[1] < fault[1]
        assert wanted["tail"][-1]["call"]["trace"]["native_effects"] == []
    elif axis == "event_numbering":
        assert [row[0] for row in wanted["final"]["state"]["history"]] == [case["limit"], case["limit"] + 1]
        assert [row[0] for row in omitted["final"]["state"]["history"]] == [1, 2]
    elif axis == "checkpoint_interval":
        correct, fault = wanted["recovery"][0]["recovery"], omitted["recovery"][0]["recovery"]
        assert correct["checkpoint"] > 0 and fault["checkpoint"] == 0
        assert len(correct["suffix"]) < len(fault["suffix"])
        assert wanted["recovery"][0]["state"] == omitted["recovery"][0]["state"]
    elif axis == "journal_recovery":
        key = case["prefix"][0]["key"]
        assert key in wanted["tail"][-1]["after"]["recovery"]["lookup_keys"]
        assert key not in omitted["tail"][-1]["after"]["recovery"]["lookup_keys"]
        assert len(wanted["final"]["state"]["journal"]) == len(omitted["final"]["state"]["journal"])
        assert wanted["tail"][-1]["call"]["output"]["reply"] == wanted["prefix_acks"][0]["output"]["reply"]
        assert omitted["tail"][-1]["call"]["output"]["reply"] == [13, 0]
        assert omitted["tail"][-1]["call"]["trace"]["native_effects"] == []
    elif axis == "replay_boundary":
        assert [row["call"]["output"]["reply"][0] for row in wanted["tail"][-3:]] == [1, 8, 12]
        assert [row["call"]["output"]["reply"][0] for row in omitted["tail"][-3:]] == [12, 12, 12]
        after_later = wanted["tail"][0]["after"]
        assert all(row["after"] == after_later and row["call"]["trace"]["native_effects"] == []
                   for row in wanted["tail"][-3:])
    counts["distinguished_policy_omissions"] += 1
    counts["crashes_" + case["cut"]] += 1
    counts["logical_expiry_events_final"] += len(wanted["final"]["state"]["history"])
    counts["native_effect_calls_in_crashing_processes"] += len(wanted["crash"]["trace"]["native_effects"])
    counts["native_effect_calls_on_retry"] += len(wanted["retry"]["trace"]["native_effects"])
    counts["independent_reopens_at_crash_and_retry"] += len(wanted["recovery"]) + len(wanted["retry_after"])
    return wanted, omitted


def audit(root):
    previous = ancestry()
    domain = runpy.run_path(str(HERE.parent / "T08-ORDER-COMPOSITION-01/run.py"))
    records = private_read(root, "manifest.json")
    cases = [entry["case"] for entry in records]
    assert len(cases) == len({case["id"] for case in cases}) == 10
    assert Counter((case["axis"], case["cut"]) for case in cases) == dict.fromkeys(product(AXES, CUTS), 1)
    ledger = sealed_roster(records)
    assert ledger == private_read(root, "frozen-commitments.json")
    first = private_read(root, "observation-first.json")
    second = private_read(root, "observation-second.json")
    assert normalized_receipt(first) == normalized_receipt(second)
    assert first["optimization"] == "O0" and second["optimization"] == "O3"
    assert first["baseline"] == BASELINE and first["server_sha256"] == previous["server_sha256"]
    pins = first["provider_pins"]
    assert pins["checkout_status"] == "VERIFIED"
    assert all(pins[name] == previous[name] for name in ("stock_ids", "pricing_ids", "checkout_ids", "checkout_call"))
    rows = {"reference": [], "omitted_policy": []}
    counts = Counter()
    for case in cases:
        wanted, omitted = audit_case(case, domain, counts)
        rows["reference"].append(wanted)
        rows["omitted_policy"].append(omitted)
    assert first["observations"] == rows
    return {
        "baseline": BASELINE, "server_sha256": first["server_sha256"], "python": first["python"],
        "rustc": first["rustc"], "sqlite_source_id": first["sqlite_source_id"], "sqlite_version": first["sqlite_version"],
        "checkout_status_with_exact_pins": "VERIFIED",
        "durable_proof_scope": "single-writer SQLite process-fault observations",
        "reference_divergences": 0, "matching_replays": ["O0_seed37", "O3_seed91"],
        "participant_trials": 0, "reference_coverage_per_replay": dict(counts),
        "inputs_sha256": {name: sha256((HERE / name).read_bytes()).hexdigest()
                          for name in ("audit.py", "case_storage.py", "check.py", "oracle.py", "protocol.json", "worker.py")},
    }, ledger


def normalized_receipt(receipt):
    return {key: value for key, value in receipt.items() if key != "optimization"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=restricted)
    parser.add_argument("--emit", choices=("aggregate", "commitments"))
    args = parser.parse_args()
    ancestry()
    if args.private_root:
        try:
            aggregate, commitments = audit(args.private_root)
            if args.emit:
                print(json.dumps(aggregate if args.emit == "aggregate" else commitments, indent=2, sort_keys=True))
            else:
                assert aggregate == json.loads(AGGREGATE.read_bytes())
                assert commitments == json.loads(COMMITMENTS.read_bytes())
        except Exception as error:
            raise SystemExit(f"Private T12 audit failed ({type(error).__name__}). No case details were emitted.") from None
    elif args.emit:
        parser.error("private custody is required to emit")
    else:
        roster = json.loads(COMMITMENTS.read_bytes())["cases"]
        assert len(roster) == len({row["sha256"] for row in roster}) == len({row["id"] for row in roster}) == 10
        assert all(len(row["sha256"]) == 64 and len(row["id"]) == 24 for row in roster)
        aggregate = json.loads(AGGREGATE.read_bytes())["reference_coverage_per_replay"]
        assert aggregate["distinguished_policy_omissions"] == 10
        assert aggregate["crashes_before_commit"] == aggregate["crashes_after_commit"] == 5
