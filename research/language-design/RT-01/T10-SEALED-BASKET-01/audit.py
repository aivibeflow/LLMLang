"""Reconcile T10 evidence with independent stock, pricing and journal predictions."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json

from case_storage import AXES, BASELINE, HERE, INVENTORY, PROTOCOL, STARTERS, private_read, restricted, sealed_roster
from oracle import native_projection

AGGREGATE = HERE / "organizer-audit.json"
COMMITMENTS = HERE / "private-commitments.json"
DOMAIN_START = 8
ORDER_START = DOMAIN_START + 6
JOURNAL_START = ORDER_START + 16 * 14


def prior_evidence():
    previous = json.loads((HERE.parent / "T10-BASKET-COMPOSITION-01/evidence.json").read_bytes())
    assert previous["initial_stocks"] == list(range(5))
    assert previous["server_sha256"] == PROTOCOL["server_sha256"]
    return previous


def order_projection(row, order_id):
    offset = ORDER_START + 14 * (order_id - 1)
    return row[offset:offset + 14]


def audit_case(index, case, coverage):
    assert case["baseline"] == BASELINE and case["parent"] == "T10"
    assert case["inventory"] == INVENTORY and case["split"] == "held_development"
    assert case["permissions"] == "organizer_only"
    assert len(case["totals"]) == 2 and all(4 < total <= 20 for total in case["totals"])
    history = case["history"]
    for event in history:
        assert 1 <= event["key"] <= 16 and 1 <= event["order"] <= 16
        assert event["action"] in (0, 1, 2) and event["member"] in (0, 1)
        if event["action"] == 0:
            assert 1 <= len(event["lines"]) <= 4 and sum(amount for _, amount in event["lines"]) <= 20
            assert all(item in (1, 2) and 1 <= amount <= 20 for item, amount in event["lines"])
        else:
            assert event["lines"] == [] and event["member"] == 0
    original = history[0]
    assert (len({product for product, _ in original["lines"]}) == len(original["lines"])) == (case["starter"] == STARTERS[0])
    wanted = list(native_projection(index, case))
    omitted = list(native_projection(index, case, omit=True))
    assert wanted[0] == omitted[0] and wanted[0][2] == 1 and wanted[0][4] > 0
    assert wanted[0][7] == 1
    assert wanted[1][2:4] == wanted[0][2:4] and wanted[1][4:8] == [0, 0, 0, 0]
    assert wanted[2][2:4] == [8, 0] and wanted[2][4:8] == [0, 0, 0, 0]
    assert wanted[0][8:] == wanted[1][8:] == wanted[2][8:]
    assert history[2]["lines"] == original["lines"][::-1]
    assert wanted[-1][2:4] == wanted[0][2:4] and wanted[-1][4:8] == [0, 0, 0, 0]
    assert wanted[-1][8:] == wanted[-2][8:]
    coverage["replayed_retained_baskets"] += 1
    coverage["reordered_payload_conflicts"] += 1
    coverage["actual_base_holds_" + case["starter"]] += 1
    focus, fault = wanted[3], omitted[3]
    axis = case["axis"]
    assert focus != fault
    if axis in ("basket_bound", "duplicate_product", "quantity_cap"):
        assert focus[2] == {"basket_bound": 9, "duplicate_product": 10, "quantity_cap": 11}[axis]
        assert fault[2] == 1 and fault[4] >= 1 and focus[8:JOURNAL_START] == wanted[2][8:JOURNAL_START]
        assert focus[4:8] == [0, 0, 0, 0]
    elif axis == "stock_priority":
        assert focus[2:4] == [3, 2] and fault[2:4] == [3, 1]
        assert wanted[4][2:4] == omitted[4][2:4] == [3, 1]
        assert focus[8:JOURNAL_START] == wanted[4][8:JOURNAL_START] == wanted[2][8:JOURNAL_START]
        assert focus[4:8] == wanted[4][4:8] == [0, 0, 0, 0]
    elif axis == "basket_rebate":
        assert focus[2] == fault[2] == 1 and focus[3] > fault[3]
        assert focus[4:ORDER_START] == fault[4:ORDER_START] and focus[7] == fault[7] == 1
    coverage["distinguished_policy_omissions"] += 1

    legacy = next(i for i, e in enumerate(history) if e["form"] == "legacy")
    assert wanted[legacy][2] == 1 and wanted[legacy][7] == 1
    assert wanted[legacy + 1][2:4] == wanted[legacy][2:4]
    assert wanted[legacy + 1][4:8] == [0, 0, 0, 0]
    assert wanted[legacy + 1][8:] == wanted[legacy][8:]
    assert wanted[-3][2] == 4 and wanted[-3][5] > 0
    assert wanted[-2][2] == 5 and wanted[-2][6] > 0
    for before, after in zip(wanted, wanted[1:]):
        if after[2] not in (1, 4, 5):
            assert before[DOMAIN_START:JOURNAL_START] == after[DOMAIN_START:JOURNAL_START]
        if after[2] in (4, 5):
            affected_order = history[after[1]]["order"]
            assert order_projection(before, affected_order)[1:] == order_projection(after, affected_order)[1:]
    coverage["legacy_singleton_replays"] += 1
    coverage["native_cancellations"] += 1
    coverage["native_shipments"] += 1
    coverage["native_holds"] += sum(row[4] for row in wanted)
    coverage["native_rebate_calls"] += sum(row[7] for row in wanted)
    coverage["command_observations"] += len(wanted)
    return wanted, omitted


def audit(root):
    previous = prior_evidence()
    records = private_read(root, "manifest.json")
    cases = [entry["case"] for entry in records]
    assert len(cases) == len({case["id"] for case in cases}) == 10
    assert Counter((case["axis"], case["starter"]) for case in cases) == dict.fromkeys(product(AXES, STARTERS), 1)
    ledger = sealed_roster(records)
    assert ledger == private_read(root, "frozen-commitments.json")
    first = private_read(root, "observation-first.json")
    second = private_read(root, "observation-second.json")
    assert first == second and first["baseline"] == BASELINE and first["server_sha256"] == previous["server_sha256"]
    assert first["provider_pins"]["pricing_status"] == "VERIFIED"
    assert all(first["provider_pins"][name] == previous[name] for name in ("stock_ids", "price_ids"))
    expected = {"reference": [], "omitted_policy": []}
    coverage = Counter()
    for index, case in enumerate(cases):
        wanted, omitted = audit_case(index, case, coverage)
        expected["reference"].extend(wanted)
        expected["omitted_policy"].extend(omitted)
    assert first["observations"] == dict.fromkeys(("O0", "O3"), expected)
    return {
        "baseline": BASELINE, "server_sha256": first["server_sha256"], "python": first["python"],
        "rustc": first["rustc"], "pricing_status": "VERIFIED", "host_state_proof": "FINITE_EXECUTION_ONLY",
        "reference_divergences": 0, "matched_native_and_host_optimizations": ["O0", "O3"],
        "matching_hash_seed_executions": 2, "participant_trials": 0, "coverage": dict(coverage),
        "inputs_sha256": {name: sha256((HERE / name).read_bytes()).hexdigest()
                          for name in ("audit.py", "case_storage.py", "check.py", "drive.rs", "oracle.py", "protocol.json")},
    }, ledger


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=restricted)
    parser.add_argument("--emit", choices=("aggregate", "commitments"))
    args = parser.parse_args()
    prior_evidence()
    if args.private_root:
        try:
            aggregate, commitments = audit(args.private_root)
            if args.emit:
                print(json.dumps(aggregate if args.emit == "aggregate" else commitments, indent=2, sort_keys=True))
            else:
                assert aggregate == json.loads(AGGREGATE.read_bytes())
                assert commitments == json.loads(COMMITMENTS.read_bytes())
        except Exception as error:
            raise SystemExit(f"Private T10 audit failed ({type(error).__name__}). No case details were emitted.") from None
    elif args.emit:
        parser.error("private custody is required to emit")
    else:
        ledger = json.loads(COMMITMENTS.read_bytes())["cases"]
        assert len(ledger) == len({row["sha256"] for row in ledger}) == len({row["id"] for row in ledger}) == 10
        assert all(len(row["sha256"]) == 64 and len(row["id"]) == 24 for row in ledger)
        aggregate = json.loads(AGGREGATE.read_bytes())
        assert aggregate["coverage"]["distinguished_policy_omissions"] == 10
        assert aggregate["coverage"]["actual_base_holds_disjoint_products"] == 5
        assert aggregate["coverage"]["actual_base_holds_repeated_products"] == 5
