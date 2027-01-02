"""Audit the T08 commitment roster and independent order and stock projections."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json

from case_storage import AXES, BASELINE, HERE, INVENTORY, PROTOCOL, STARTERS, private_read, restricted, sealed_roster
from oracle import simulate

AGGREGATE = HERE / "organizer-audit.json"
COMMITMENTS = HERE / "private-commitments.json"


def prior_receipt():
    prior = json.loads((HERE.parent / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
    assert prior["stocks"] == [0, 1, 2, 3] and prior["state_count"] == 5936
    assert prior["server_sha256"] == PROTOCOL["server_sha256"]
    return prior


def record(row, identifier):
    offset = 9 + 7 * (identifier - 1)
    return row[offset:offset + 7]


def audit_case(case, coverage):
    assert case["baseline"] == BASELINE and case["parent"] == "T08"
    assert case["split"] == "held_development"
    assert case["rule_inventory"] == list(INVENTORY) and case["permissions"] == "organizer_only_local"
    assert len(case["totals"]) == 2 and all(3 < total <= 20 for total in case["totals"])
    prefix = case["prefix"]
    axis = case["axis"]
    limit = case["limit"]
    commands = case["commands"]
    schedule = prefix + commands
    assert all(step[5] >= 0 for step in schedule)
    assert all(before[5] < after[5] for before, after in zip(schedule, schedule[1:]))
    for action, identifier, product, quantity, member, _ in schedule:
        assert action in (0, 1, 2) and 1 <= identifier <= 16
        if action == 0:
            assert product in (1, 2) and 1 <= quantity <= 20 and member in (0, 1)
        else:
            assert (product, quantity, member) == (0, 0, 0)
    reference = list(simulate(case))
    omission = list(simulate(case, apply_change=False))
    head = len(prefix)
    assert reference[:head] == omission[:head]
    if case["starter"] == STARTERS[1]:
        assert head and [row[1] for row in reference[:head]] == [1, 4, 1, 5]
        assert [record(reference[head - 1], identifier)[0] for identifier in (1, 2)] == [2, 3]
        coverage["actual_mixed_terminal_starters"] += 1
    else:
        assert not prefix
    later = list(zip(commands, reference[head:], omission[head:], strict=True))
    assert any(wanted[1] == omitted[1] == 1 for _, wanted, omitted in later)
    assert any(wanted != omitted for _, wanted, omitted in later)
    coverage["distinguished_policy_omissions"] += 1
    if axis == "cancel_window":
        assert any(wanted[1] == 8 and omitted[1] == 4 for _, wanted, omitted in later)
        assert any(wanted[1] == 4 and command[5] - record(wanted, command[1])[5] == limit
                   for command, wanted, _ in later)
    elif axis == "terminal_reply":
        assert {wanted[1] for _, wanted, _ in later} >= {7, 9, 10}
        assert all(omitted[1] == 7 and wanted[2] == record(wanted, command[1])[4]
                   for command, wanted, omitted in later if wanted[1] in (9, 10))
    elif axis == "duplicate_priority":
        assert any(wanted[1] == 3 and omitted[1] == 2 for _, wanted, omitted in later)
        assert any(wanted[1] == omitted[1] == 2 for _, wanted, omitted in later)
    elif axis == "order_id_reuse":
        assert any(wanted[1] == 3 and omitted[1] == 2 and record(wanted, command[1])[0] == 2
                   for command, wanted, omitted in later)
        assert any(wanted[1] == 1 and omitted[1] == 2 and record(wanted, command[1])[6] == 2
                   for command, wanted, omitted in later)
        assert any(wanted[1] == 2 and record(wanted, command[1])[0] == 3 for command, wanted, _ in later)
    elif axis == "shipping_restriction":
        assert any(wanted[1] == 11 and omitted[1] == 5 for _, wanted, omitted in later)
        assert any(wanted[1] == 5 and record(wanted, command[1])[2] == limit for command, wanted, _ in later)
    for before, after in zip(reference, reference[1:]):
        if after[1] not in (1, 4, 5):
            assert before[3:] == after[3:]
            coverage["unchanged_result_frames"] += 1
        if after[1] in (4, 5):
            order_id = schedule[after[0]][1]
            assert record(before, order_id)[1:] == record(after, order_id)[1:]
            coverage["terminal_quote_preservations"] += 1
    coverage["base_prefix_commands"] += head
    coverage["changed_stage_commands"] += len(commands)
    return reference, omission


def private_audit(root):
    prior = prior_receipt()
    records = private_read(root, "manifest.json")
    cases = [entry["case"] for entry in records]
    assert len(cases) == len({case["id"] for case in cases}) == 10
    assert Counter((case["axis"], case["starter"]) for case in cases) == dict.fromkeys(product(AXES, STARTERS), 1)
    assert sealed_roster(records) == private_read(root, "frozen-commitments.json")
    first = private_read(root, "observation-first.json")
    second = private_read(root, "observation-second.json")
    assert first == second and first["baseline"] == BASELINE and first["server_sha256"] == prior["server_sha256"]
    assert first["provider_receipt"]["checkout_status"] == "VERIFIED"
    assert all(first["provider_receipt"][key] == prior[key]
               for key in ("stock_ids", "pricing_ids", "checkout_ids", "checkout_call"))
    variants = {"reference": [], "omitted_policy": []}
    coverage = Counter()
    for case_index, case in enumerate(cases):
        reference, omission = audit_case(case, coverage)
        variants["reference"].extend([case_index, *row] for row in reference)
        variants["omitted_policy"].extend([case_index, *row] for row in omission)
    assert first["optimizations"] == dict.fromkeys(("O0", "O3"), variants)
    return {
        "baseline": BASELINE,
        "server_sha256": first["server_sha256"],
        "python": first["python"],
        "rustc": first["rustc"],
        "published_dependency_check": {"exact_stock_and_pricing_pins": True, "checkout_status": "VERIFIED"},
        "host_order_contract": "FINITE_EXECUTION_ONLY",
        "native_rows_per_variant_and_optimization": len(variants["reference"]),
        "matching_hash_seed_executions": 2,
        "matched_optimizations": ["O0", "O3"],
        "reference_divergences": 0,
        "participant_trials": 0,
        "coverage": dict(coverage),
        "inputs_sha256": {name: sha256((HERE / name).read_bytes()).hexdigest()
                          for name in ("case_storage.py", "check.py", "drive.rs", "oracle.py", "protocol.json")},
    }, sealed_roster(records)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=restricted)
    parser.add_argument("--emit", choices=("aggregate", "commitments"))
    args = parser.parse_args()
    prior_receipt()
    if args.private_root:
        try:
            aggregate, commitments = private_audit(args.private_root)
            if args.emit:
                print(json.dumps(aggregate if args.emit == "aggregate" else commitments, indent=2, sort_keys=True))
            else:
                assert aggregate == json.loads(AGGREGATE.read_bytes())
                assert commitments == json.loads(COMMITMENTS.read_bytes())
        except Exception:
            raise SystemExit("Private T08 audit failed. No case details were emitted.") from None
    elif args.emit:
        parser.error("private custody is required to emit")
    else:
        ledger = json.loads(COMMITMENTS.read_bytes())["cases"]
        assert len(ledger) == len({row["sha256"] for row in ledger}) == len({row["id"] for row in ledger}) == 10
        assert all(len(row["sha256"]) == 64 and len(row["id"]) == 24 for row in ledger)
        totals = json.loads(AGGREGATE.read_bytes())
        assert totals["coverage"]["distinguished_policy_omissions"] == 10
        assert totals["coverage"]["actual_mixed_terminal_starters"] == 5
        assert totals["published_dependency_check"]["checkout_status"] == "VERIFIED"
