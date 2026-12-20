"""Audit actual T13 contention, durable observations and independent serial witnesses."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json

from case_storage import AXES, BASELINE, HERE, INVENTORY, PROTOCOL, STARTERS, private_read, restricted, sealed_roster
from oracle import initial, witnesses

AGGREGATE = HERE / "organizer-audit.json"
COMMITMENTS = HERE / "private-commitments.json"


def ancestry():
    public = json.loads((HERE.parent / "T13-CONCURRENT-RESERVATIONS-01/evidence.json").read_bytes())
    prior = json.loads((HERE.parent / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
    assert public["histories_per_optimization"] == 15 and public["busy_attempts"] == 26
    assert public["server_sha256"] == prior["server_sha256"] == PROTOCOL["server_sha256"]
    return prior


def checked_intervals(observation, expected_actors):
    invoked, returned, committed, refused = set(), set(), set(), set()
    owner = None
    busy, steps = 0, 0
    actual_commit_order = []
    assert observation["reopened"][0] == observation["reopened"][1]
    for event, actor in observation["events"]:
        assert actor in expected_actors
        if event == "invoke":
            assert actor not in invoked
            invoked.add(actor)
        elif event == "return":
            assert actor in (committed | refused) and actor not in returned
            returned.add(actor)
        else:
            assert actor in invoked and actor not in returned
            steps += 1
            if event == "stage":
                assert owner is None
                owner = actor
            elif event == "busy":
                assert owner is not None and owner != actor
                busy += 1
            elif event == "commit":
                assert owner == actor and actor not in committed and actor not in refused
                owner = None
                committed.add(actor)
                actual_commit_order.append(actor)
            elif event == "refuse_width":
                assert actor not in refused and actor not in committed
                assert observation["replies"][str(actor)] == [9, 0]
                refused.add(actor)
    assert invoked == returned == expected_actors
    assert owner is None and 1 <= busy and steps <= 12
    assert busy == len(committed) * (len(committed) - 1) // 2
    return busy, steps, actual_commit_order


def audit_case(case, correct, omitted, counts):
    assert case["baseline"] == BASELINE and case["parent"] == "T13"
    assert case["split"] == "held_development" and case["inventory"] == INVENTORY
    assert case["permissions"] == "organizer_only" and 0 <= case["tick"] <= 1000
    assert len(case["totals"]) == 2 and all(4 < stock <= 20 for stock in case["totals"])
    assert 2 <= len(case["requests"]) <= 3
    for request in case["prefix"] + case["requests"]:
        assert request["action"] in (0, 1, 2)
        assert all(1 <= request[name] <= 16 for name in ("key", "order", "group"))
        if request["action"] == 0:
            lines = request["lines"]
            assert 1 <= len(lines) <= 4 and 1 <= sum(amount for _, amount in lines) <= 20
            assert all(item in (1, 2) and 1 <= quantity <= 20 for item, quantity in lines)
            expected_products = {1} if case["starter"] == STARTERS[0] else {1, 2}
            assert {item for item, _ in lines} == expected_products
        else:
            assert not request["lines"] and request["member"] == 0
    state, starter = initial(case)
    for observation in (correct, omitted):
        assert observation["initial"] == state and observation["starter"] == starter
    axis = case["axis"]
    actors = set(range(len(case["requests"])))
    busy, steps, commit_order = checked_intervals(correct, actors)
    _, _, omitted_order = checked_intervals(omitted, actors)
    assert commit_order in witnesses(case, correct, axis)
    assert omitted_order in witnesses(case, omitted, None)
    assert not witnesses(case, omitted, axis)
    replies = [correct["replies"][str(index)][0] for index in range(len(actors))]
    wrong = [omitted["replies"][str(index)][0] for index in range(len(actors))]
    if axis == "batch_width":
        assert replies == [1, 1, 9] and wrong == [1, 1, 1]
    elif axis == "precedence":
        assert replies == [3, 1] and wrong == [1, 3]
    elif axis == "shared_key_rule":
        assert replies == [1, 1, 1] and wrong == [1, 8, 1]
        assert correct["replies"]["0"] == correct["replies"]["2"] and correct["effects"]["2"] == [0, 0, 0, 0]
    elif axis == "capacity_limit":
        assert replies == [1, 10] and wrong == [1, 1]
    elif axis == "cancellation_priority":
        assert replies == [7, 1, 4] and wrong == [5, 3, 7]
        assert starter[0][0][0] == 1 and starter[0][1][0] in (1, 2)
    for index, reply in enumerate(replies):
        if reply not in (1, 4, 5):
            assert correct["effects"][str(index)] == [0] * 4
    counts["distinguished_policy_omissions"] += 1
    counts["observed_writer_busy"] += busy
    counts["writer_and_admission_steps"] += steps
    counts["completed_requests"] += len(replies)
    counts["fresh_sqlite_reopens"] += len(correct["reopened"])
    counts["actual_native_holds"] += sum(row[0] for row in correct["effects"].values())
    counts["actual_terminal_native_releases"] += sum(row[1] for row in correct["effects"].values())
    counts["actual_native_rebate_calls"] += sum(row[3] for row in correct["effects"].values())
    return steps


def audit(root):
    prior = ancestry()
    records = private_read(root, "manifest.json")
    cases = [entry["case"] for entry in records]
    assert len(cases) == len({case["id"] for case in cases}) == 10
    assert Counter((case["axis"], case["starter"]) for case in cases) == dict.fromkeys(product(AXES, STARTERS), 1)
    ledger = sealed_roster(records)
    assert ledger == private_read(root, "frozen-commitments.json")
    first = private_read(root, "observation-first.json")
    second = private_read(root, "observation-second.json")
    assert first["optimization"] == "O0" and second["optimization"] == "O3"
    assert {k: v for k, v in first.items() if k != "optimization"} == {k: v for k, v in second.items() if k != "optimization"}
    assert first["baseline"] == BASELINE and first["server_sha256"] == prior["server_sha256"]
    pins = first["provider_pins"]
    assert pins["pricing_status"] == "VERIFIED"
    assert all(pins[key] == prior[key] for key in ("stock_ids", "pricing_ids"))
    counts = Counter()
    steps = [audit_case(case, correct, omitted, counts) for case, correct, omitted in
             zip(cases, first["observations"]["reference"], first["observations"]["omitted_policy"], strict=True)]
    return {
        "baseline": BASELINE, "server_sha256": first["server_sha256"], "python": first["python"],
        "rustc": first["rustc"], "sqlite_source_id": first["sqlite_source_id"], "sqlite_version": first["sqlite_version"],
        "pricing_contract_status": "VERIFIED", "maximum_reference_writer_and_admission_steps": max(steps),
        "reference_coverage_per_replay": dict(counts), "matching_replays": ["O0_seed37", "O3_seed91"],
        "participant_trials": 0, "host_proof_scope": "finite controlled SQLite writer histories",
        "inputs_sha256": {name: sha256((HERE / name).read_bytes()).hexdigest()
                          for name in ("audit.py", "case_storage.py", "check.py", "host.py", "native.rs",
                                       "oracle.py", "protocol.json")},
    }, ledger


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
            raise SystemExit(f"Private T13 audit failed ({type(error).__name__}). No case details were emitted.") from None
    elif args.emit:
        parser.error("private custody is required to emit")
    else:
        ledger = json.loads(COMMITMENTS.read_bytes())["cases"]
        assert len(ledger) == len({row["sha256"] for row in ledger}) == len({row["id"] for row in ledger}) == 10
        assert all(len(row["sha256"]) == 64 and len(row["id"]) == 24 for row in ledger)
        coverage = json.loads(AGGREGATE.read_bytes())["reference_coverage_per_replay"]
        assert coverage["distinguished_policy_omissions"] == 10
