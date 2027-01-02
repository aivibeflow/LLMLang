"""Audit private T15 choices and actual basket replays against independent calculations."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json

from case_storage import AXES, BASELINE, HERE, INVENTORY, PROTOCOL, STARTERS, private_read, restricted, sealed_roster
from oracle import choice, output_rows

AGGREGATE = HERE / "organizer-audit.json"
COMMITMENTS = HERE / "private-commitments.json"
STOCK_START, ORDER_START = 8, 14
JOURNAL_START = ORDER_START + 16 * 18


def ancestry():
    previous = json.loads((HERE.parent / "T15-PROMOTION-CHOICE-01/evidence.json").read_bytes())
    assert previous["cases_per_variant_and_build"] == 320008
    assert previous["server_sha256"] == PROTOCOL["server_sha256"]
    assert previous["outcomes"]["reference"]["verification"] == "NO_OBLIGATIONS"
    return json.loads((HERE.parent / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())


def order(row, identifier):
    offset = ORDER_START + (identifier - 1) * 18
    return row[offset:offset + 18]


def audit_case(case, observed, counts):
    assert case["baseline"] == BASELINE and case["parent"] == "T15"
    assert case["split"] == "held_development" and case["permissions"] == "organizer_only"
    assert case["inventory"] == INVENTORY
    assert len(case["prices"]) == len(case["totals"]) == 2
    assert all(0 <= price <= 2000 for price in case["prices"])
    assert all(0 <= total <= 20 for total in case["totals"])
    original = case["history"][0]
    gross = sum(case["prices"][item - 1] * qty for item, qty in original["lines"])
    assert gross == case["probes"][0][0] and original["flags"] == case["probes"][0][1:]
    assert len({item for item, _ in original["lines"]}) < len(original["lines"])
    for event in case["history"]:
        assert 1 <= event["key"] <= 16 and 1 <= event["order"] <= 16 and event["action"] in (0, 1, 2)
        assert len(event["flags"]) == 3 and all(value in (-1, 0, 1) for value in event["flags"])
        if event["action"] == 0:
            assert 1 <= len(event["lines"]) <= 4 and sum(qty for _, qty in event["lines"]) <= 20
            assert all(item in (1, 2) and 1 <= qty <= 20 for item, qty in event["lines"])
        else:
            assert not event["lines"]
    for point in case["probes"]:
        assert 0 <= point[0] <= 40000 and all(flag in (0, 1) for flag in point[1:])
    anchor_tag, anchor_discount, winners = choice(case["probes"][0], case["policy"])
    assert (len(winners) == 1) == (case["starter"] == "unique_winner")
    counts[case["starter"]] += 1
    wanted = list(output_rows(case, omit=False))
    omitted = list(output_rows(case, omit=True))
    assert observed == {"reference": wanted, "omission": omitted}
    probes = len(case["probes"])
    witness, omitted_witness = wanted[1], omitted[1]
    assert witness != omitted_witness
    if case["axis"] == "priority":
        assert witness[2] == omitted_witness[2] and witness[1] != omitted_witness[1]
        if case["starter"] == "unique_winner":
            assert wanted[0] == omitted[0]
        counts["priority_tag_only_witnesses"] += 1
    if case["axis"] in ("membership_exclusion", "stacking"):
        assert wanted[2] == omitted[2]
    if case["axis"] == "amount_cap":
        assert witness[2] <= case["policy"]["cap"] < omitted_witness[2]
    assert wanted[3] == wanted[4]
    rows = wanted[probes:]
    first = rows[0]
    assert first[2:8] == [1, gross - anchor_discount, 1, 0, 0, 1]
    assert order(first, original["order"])[0:4] == [1, anchor_tag, anchor_discount, gross - anchor_discount]
    assert rows[1][2:4] == first[2:4] and rows[2][2] == 8
    assert rows[1][4:8] == rows[2][4:8] == [0, 0, 0, 0]
    assert rows[1][8:] == first[8:] == rows[2][8:]
    assert rows[3][2:4] == rows[4][2:4] and rows[4][8:] == rows[3][8:]
    assert rows[4][4:8] == [0, 0, 0, 0]
    assert rows[5][2] == 8 and rows[5][4:8] == [0, 0, 0, 0] and rows[5][8:] == rows[4][8:]
    assert rows[6][2] == 3 and rows[6][4:8] == [0, 0, 0, 0]
    assert rows[6][STOCK_START:JOURNAL_START] == rows[5][STOCK_START:JOURNAL_START]
    assert rows[7][2] == 4 and rows[8][2] == 5
    assert order(rows[7], original["order"])[1:4] == order(first, original["order"])[1:4]
    counts["changed_policy_witnesses"] += 1
    counts["direct_tag_amount_pairs"] += probes
    counts["stateful_command_observations"] += len(rows)
    counts["native_chooser_calls_in_baskets"] += sum(row[7] for row in rows)
    counts["native_stock_holds"] += sum(row[4] for row in rows)
    counts["cached_inert_flag_conflicts"] += 1
    counts["untouched_shortages"] += 1


def comparable(receipt):
    result = {key: value for key, value in receipt.items() if key not in ("optimization", "cases")}
    result["cases"] = [
        {"observed": row["observed"], "ordinary": {key: value for key, value in row["ordinary"].items()
                                                  if key not in ("snapshot", "library_sha256")}}
        for row in receipt["cases"]
    ]
    return result


def audit(root):
    previous = ancestry()
    records = private_read(root, "manifest.json")
    cases = [entry["case"] for entry in records]
    assert len(cases) == len({case["id"] for case in cases}) == 10
    assert Counter((case["axis"], case["starter"]) for case in cases) == dict.fromkeys(product(AXES, STARTERS), 1)
    ledger = sealed_roster(records)
    assert ledger == private_read(root, "frozen-commitments.json")
    first = private_read(root, "observation-first.json")
    second = private_read(root, "observation-second.json")
    assert first["optimization"] == "O0" and second["optimization"] == "O3"
    assert comparable(first) == comparable(second)
    assert first["baseline"] == BASELINE and first["server_sha256"] == PROTOCOL["server_sha256"]
    assert first["stock_ids"] == previous["stock_ids"]
    counts = Counter()
    for case, result in zip(cases, first["cases"], strict=True):
        proof = result["ordinary"]
        assert proof["verifier"] == "NO_OBLIGATIONS" and proof["build_verification"] == "unchecked"
        for kind in ("reference", "omission"):
            chooser = proof["ids"]["choose_" + kind]
            assert chooser in proof["canonical_bodies"]["project_" + kind]
        audit_case(case, result["observed"], counts)
    return {
        "baseline": BASELINE, "server_sha256": first["server_sha256"], "python": first["python"], "rustc": first["rustc"],
        "pricing_state_proof": "NO_OBLIGATIONS", "native_build_status": "unchecked",
        "comparison_scope": "ordinary native tag and amount, checked independently on private probe histories",
        "matched_profiles": ["O0_seed37", "O3_seed91"], "participant_trials": 0,
        "reference_coverage_per_profile": dict(counts),
        "inputs_sha256": {name: sha256((HERE / name).read_bytes()).hexdigest()
                          for name in ("audit.py", "bodies.json", "case_storage.py", "check.py",
                                       "native.rs", "oracle.py", "protocol.json")},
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
            raise SystemExit(f"Private T15 audit failed ({type(error).__name__}). No case details were emitted.") from None
    elif args.emit:
        parser.error("private custody is required to emit")
    else:
        ledger = json.loads(COMMITMENTS.read_bytes())["cases"]
        assert len(ledger) == len({row["id"] for row in ledger}) == len({row["sha256"] for row in ledger}) == 10
        assert all(len(row["sha256"]) == 64 and len(row["id"]) == 24 for row in ledger)
        counts = json.loads(AGGREGATE.read_bytes())["reference_coverage_per_profile"]
        assert counts["changed_policy_witnesses"] == 10
        assert counts["unique_winner"] == counts["tied_offers"] == 5
