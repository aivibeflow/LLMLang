"""Independently check every T11 time, release and journal observation."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json

from case_storage import AXES, BASELINE, HERE, INVENTORY, PROTOCOL, STARTERS, private_read, restricted, sealed_roster
from oracle import expected

AGGREGATE = HERE / "organizer-audit.json"
COMMITMENTS = HERE / "private-commitments.json"
ORDER_START = 16
JOURNAL_START = ORDER_START + 16 * 15
TIMELINE_START = JOURNAL_START + 16 * 14


def ancestors():
    public = json.loads((HERE.parent / "T11-EXPIRY-COMPOSITION-01/evidence.json").read_bytes())
    packages = json.loads((HERE.parent / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
    assert public["traces"] == 666 and public["operations_per_variant_and_optimization"] == 3041
    assert public["server_sha256"] == packages["server_sha256"] == PROTOCOL["server_sha256"]
    return public, packages


def order_at(row, identifier):
    offset = ORDER_START + 15 * (identifier - 1)
    return row[offset:offset + 15]


def timeline(row):
    length = row[TIMELINE_START]
    return row[TIMELINE_START + 1:TIMELINE_START + 1 + length]


def releases(row):
    start = TIMELINE_START + 1 + row[TIMELINE_START]
    count = row[start]
    assert len(row) == start + 1 + 3 * count
    return [row[i:i + 3] for i in range(start + 1, len(row), 3)]


def audit_case(index, case, counts):
    assert case["baseline"] == BASELINE and case["parent"] == "T11"
    assert case["split"] == "held_development" and case["permissions"] == "organizer_only"
    assert case["inventory"] == INVENTORY
    assert len(case["totals"]) == 2 and all(4 < amount <= 20 for amount in case["totals"])
    history = case["history"]
    at = case["boundary_index"]
    chosen = history[at]
    axis = case["axis"]
    anchor = case["anchor_order"]
    replay = case["starter"] == "replay_first"
    assert chosen["action"] != 3 and all(step["tick"] != chosen["tick"] for step in history[:at])
    started = next(step for step in history[:at] if step["key"] == case["anchor_key"])
    assert started["action"] == 0 and started["order"] == anchor
    if replay:
        assert {k: v for k, v in started.items() if k != "tick"} == {k: v for k, v in chosen.items() if k != "tick"}
    else:
        assert chosen["key"] not in {event["key"] for event in history[:at]}
    for event in history:
        assert 0 <= event["tick"] <= 1000 and event["action"] in (0, 1, 2, 3)
        if event["action"] == 3:
            assert event["key"] == event["order"] == 0 and not event["lines"]
            continue
        assert 1 <= event["key"] <= 16 and 1 <= event["order"] <= 16 and event["member"] in (0, 1)
        if event["action"] == 0:
            assert 1 <= len(event["lines"]) <= 4 and sum(q for _, q in event["lines"]) <= 20
            assert {item for item, _ in event["lines"]} == {1, 2}
            assert all(1 <= q <= 20 for _, q in event["lines"])
        else:
            assert event["lines"] == [] and event["member"] == 0

    reference = list(expected(index, case))
    control = list(expected(index, case, omit=True))
    assert len(reference) == len(control) == len(history) and reference != control
    assert reference[0][4] == 1 and reference[0][6:10] == [2, 0, 0, 1]
    assert reference[at][4] != 12
    if axis != "maximum_tick":
        assert control[at][4] != 12
    published = next(row for event, row in zip(history, reference, strict=True) if event == started)
    if replay:
        assert reference[at][4:6] == published[4:6] and reference[at][6:10] == [0, 0, 0, 0]
    counts[case["starter"]] += 1
    counts["distinguished_policy_omissions"] += 1

    if axis == "duration":
        assert order_at(published, anchor)[2] == started["tick"] + case["limit"]
        assert order_at(control[0], anchor)[2] == started["tick"] + 5
        assert anchor in timeline(control[at]) and anchor not in timeline(reference[at])
        assert len(timeline(reference[at + 2])) > 1
    elif axis == "expiry_order":
        earlier = reference[at - 1]
        observed = timeline(reference[at])[:-1]
        deadlines = {item: order_at(earlier, item)[2] for item in observed}
        assert len(observed) == 3 and len(set(deadlines.values())) == 2
        assert observed == sorted(observed, key=lambda key: (deadlines[key], -key))
        assert timeline(control[at])[:-1] == sorted(observed) and timeline(control[at]) != timeline(reference[at])
    elif axis == "equal_time_precedence":
        outcome = timeline(reference[at])
        assert len(outcome) == (3 if replay else 2) and outcome[1] == 0
        assert outcome[0] != anchor and order_at(reference[at - 1], outcome[0])[2] < chosen["tick"]
        if replay:
            assert outcome[2] == anchor and order_at(reference[at], anchor)[0] == 4
        else:
            assert reference[at][4] == 5 and order_at(reference[at], anchor)[0] == 3
        assert anchor in timeline(control[at])[:-1]
        assert reference[at + 1][4] == 5 and control[at + 1][4] == 7
    elif axis == "grace_window":
        nominal = started["tick"] + 5
        assert order_at(published, anchor)[2] == order_at(control[0], anchor)[2] == nominal
        assert anchor not in timeline(reference[at]) and anchor in timeline(control[at])
        assert anchor not in timeline(reference[at + 1])
        assert anchor in timeline(reference[at + 2]) and reference[at + 2][2] == nominal + case["limit"]
    else:
        previous, rejected = reference[at - 2:at]
        assert rejected[2] > case["limit"] and rejected[4] == 12 and rejected[3] == previous[3]
        assert rejected[10:TIMELINE_START] == previous[10:TIMELINE_START] and not releases(rejected)
        assert control[at - 1][4] != 12 and len(timeline(control[at - 1])) > 1
        assert reference[at][3] == case["limit"] and anchor in timeline(reference[at])
        second_order = history[1]["order"]
        assert order_at(reference[at], second_order)[0] == 1
        assert order_at(reference[at], second_order)[2] > case["limit"]
        counts["held_deadlines_beyond_configured_horizon"] += 1

    assert reference[-3][4] == 8 and reference[-2][4:6] == published[4:6]
    assert reference[-2][6:10] == [0, 0, 0, 0]
    assert reference[-3][JOURNAL_START:TIMELINE_START] == reference[-4][JOURNAL_START:TIMELINE_START]
    assert reference[-2][JOURNAL_START:TIMELINE_START] == reference[-3][JOURNAL_START:TIMELINE_START]
    assert order_at(reference[-2], anchor)[1:] == order_at(published, anchor)[1:]
    fired = []
    for previous, row in zip(reference, reference[1:]):
        events = [identifier for identifier in timeline(row) if identifier]
        fired.extend(events)
        actual_releases = releases(row)
        assert [item[0] for item in actual_releases[::2]] == events
        assert len(actual_releases) == 2 * len(events)
        for identifier in events:
            assert order_at(previous, identifier)[1:] == order_at(row, identifier)[1:]
            assert order_at(row, identifier)[0] == 4
        counts["ordered_basket_expiries"] += len(events)
        counts["native_expiry_product_releases"] += len(actual_releases)
        counts["invalid_ticks"] += row[4] == 12
    assert len(fired) == len(set(fired))
    counts["native_holds"] += sum(row[6] for row in reference)
    counts["native_sales"] += sum(row[8] for row in reference)
    counts["native_rebate_calls"] += sum(row[9] for row in reference)
    counts["command_observations"] += len(reference)
    return reference, control


def audit(root):
    _, prior = ancestors()
    records = private_read(root, "manifest.json")
    cases = [entry["case"] for entry in records]
    assert len(cases) == len({case["id"] for case in cases}) == 10
    assert Counter((case["axis"], case["starter"]) for case in cases) == dict.fromkeys(product(AXES, STARTERS), 1)
    ledger = sealed_roster(records)
    assert ledger == private_read(root, "frozen-commitments.json")
    first = private_read(root, "observation-first.json")
    second = private_read(root, "observation-second.json")
    assert first == second and first["baseline"] == BASELINE and first["server_sha256"] == prior["server_sha256"]
    assert first["provider_pins"]["pricing_status"] == "VERIFIED"
    assert all(first["provider_pins"][name] == prior[name] for name in ("stock_ids", "pricing_ids"))
    counts = Counter()
    rows = {"reference": [], "omitted_policy": []}
    for index, case in enumerate(cases):
        reference, control = audit_case(index, case, counts)
        rows["reference"].extend(reference)
        rows["omitted_policy"].extend(control)
    assert first["observations"] == dict.fromkeys(("O0", "O3"), rows)
    return {
        "baseline": BASELINE, "server_sha256": first["server_sha256"], "python": first["python"],
        "rustc": first["rustc"], "pricing_status": "VERIFIED", "expiry_host_proof": "FINITE_EXECUTION_ONLY",
        "reference_divergences": 0, "matched_native_and_host_optimizations": ["O0", "O3"],
        "matching_hash_seed_executions": 2, "participant_trials": 0, "coverage": dict(counts),
        "inputs_sha256": {name: sha256((HERE / name).read_bytes()).hexdigest()
                          for name in ("audit.py", "case_storage.py", "check.py", "drive.rs", "oracle.py", "protocol.json")},
    }, ledger


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=restricted)
    parser.add_argument("--emit", choices=("aggregate", "commitments"))
    args = parser.parse_args()
    ancestors()
    if args.private_root:
        try:
            aggregate, commitments = audit(args.private_root)
            if args.emit:
                print(json.dumps(aggregate if args.emit == "aggregate" else commitments, indent=2, sort_keys=True))
            else:
                assert aggregate == json.loads(AGGREGATE.read_bytes())
                assert commitments == json.loads(COMMITMENTS.read_bytes())
        except Exception as error:
            raise SystemExit(f"Private T11 audit failed ({type(error).__name__}). No case details were emitted.") from None
    elif args.emit:
        parser.error("private custody is required to emit")
    else:
        ledger = json.loads(COMMITMENTS.read_bytes())["cases"]
        assert len(ledger) == len({row["id"] for row in ledger}) == len({row["sha256"] for row in ledger}) == 10
        assert all(len(row["sha256"]) == 64 and len(row["id"]) == 24 for row in ledger)
        aggregate = json.loads(AGGREGATE.read_bytes())["coverage"]
        assert aggregate["new_command_first"] == aggregate["replay_first"] == 5
        assert aggregate["distinguished_policy_omissions"] == 10
