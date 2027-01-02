"""Independently audit the sealed T09 prefixes and proposed distinctions."""
import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
import runpy

from case_storage import AXES, BASELINE, HERE, INVENTORY, PROTOCOL, STARTERS, private_read, restricted, sealed_roster
from oracle import expected_history

AGGREGATE = HERE / "organizer-audit.json"
COMMITMENTS = HERE / "private-commitments.json"


def public_ancestry():
    prior = json.loads((HERE.parent / "T08-ORDER-COMPOSITION-01/evidence.json").read_bytes())
    restart = json.loads((HERE.parent / "T09-IDEMPOTENT-COMPOSITION-01/evidence.json").read_bytes())
    assert prior["stocks"] == [0, 1, 2, 3]
    assert prior["server_sha256"] == restart["server_sha256"] == PROTOCOL["server_sha256"]
    assert restart["traces"] == 265 and restart["submissions_per_variant_and_optimization"] == 2329
    return prior


def audit_case(case, domain, coverage):
    assert case["baseline"] == BASELINE and case["parent"] == "T09"
    assert case["split"] == "held_development" and case["rule_inventory"] == INVENTORY
    assert case["permissions"] == "organizer_only_local"
    assert len(case["totals"]) == 2 and all(3 < total <= 20 for total in case["totals"])
    for event in case["history"]:
        if event["op"] == "advance":
            assert case["axis"] == "journal_key_rollover"
            continue
        assert event["op"] == "submit" and 1 <= event["key"] <= 16 and 1 <= event["client"] <= 16
        kind, order, item, quantity, member = event["command"]
        assert kind in (0, 1, 2) and order in (1, 2)
        if kind == 0:
            assert item in (1, 2) and 1 <= quantity <= 20 and member in (0, 1)
        else:
            assert (item, quantity, member) == (0, 0, 0)
    wanted = list(expected_history(case, domain))
    omitted = list(expected_history(case, domain, omit=True))
    assert len(wanted) == len(omitted) == len(case["history"])
    first, replay = wanted[:2]
    assert first["native_called"] and not replay["native_called"]
    assert first["reply"] == replay["reply"]
    cls = first["reply"][0]
    assert cls == (1 if case["starter"] == STARTERS[0] else 6)
    assert case["history"][0] == case["history"][1]
    assert first["orders"] == replay["orders"] and first["stock"] == replay["stock"]
    coverage[case["starter"] + "_starters"] += 1
    assert wanted != omitted
    coverage["distinguished_policy_omissions"] += 1
    observed = list(zip(case["history"], wanted, omitted, strict=True))
    if case["axis"] == "key_scope":
        assert any(e["client"] != case["history"][0]["client"] and w["native_called"] and
                   w["reply"][0] == 1 and m["reply"][0] == 8 for e, w, m in observed)
        assert len({entry[0] for entry in wanted[-1]["journal"]}) == 2
    elif case["axis"] == "rejection_caching":
        shortage = next(e for e, w, _ in observed if w["native_called"] and w["reply"][0] == 3)
        matching = [(w, m) for e, w, m in observed if e == shortage]
        assert [w["reply"][0] for w, _ in matching] == [3, 1, 1]
        assert [w["native_called"] for w, _ in matching] == [True, True, False]
        assert [m["reply"][0] for _, m in matching] == [3, 3, 3]
        assert all(entry[2] != shortage["key"] for entry in matching[0][0]["journal"])
    elif case["axis"] == "payload_equivalence":
        orig = case["history"][0]
        assert any(e["label"] != orig["label"] and e["command"] == orig["command"] and
                   w["reply"] == first["reply"] and m["reply"][0] == 8 for e, w, m in observed)
        assert any(e["command"] != orig["command"] and e["key"] == orig["key"] and
                   w["reply"][0] == 8 and m["reply"][0] == 8 for e, w, m in observed)
        assert all(entry[3] == orig for entry in wanted[-1]["journal"] if entry[2] == orig["key"])
    elif case["axis"] == "retry_counter":
        key = case["history"][0]["key"]
        counts = [next(entry[-1] for entry in row["journal"] if entry[2] == key) for row in wanted]
        assert counts == [0, 1, 1, 2, 2, 3]
        assert all(entry[-1] == 0 for row in omitted for entry in row["journal"])
        for index, row in enumerate(wanted[1:], 1):
            if counts[index] > counts[index - 1]:
                assert not row["native_called"]
                coverage["counted_exact_reads"] += 1
    elif case["axis"] == "journal_key_rollover":
        assert wanted[2]["reply"] == omitted[2]["reply"] == [9, 0]
        assert wanted[2]["generation"] == omitted[2]["generation"] == 1
        orig = case["history"][0]
        assert wanted[3]["reply"] == wanted[5]["reply"] == first["reply"]
        assert not wanted[3]["native_called"] and not wanted[5]["native_called"]
        assert any(e["op"] == "submit" and e["epoch"] == 1 and w["native_called"] and
                   w["reply"][0] == 1 and m["reply"][0] == 8 for e, w, m in observed)
        assert any(w["reply"][0] == 10 and not w["native_called"] for _, w, _ in observed)
        assert {entry[1] for entry in wanted[-1]["journal"] if entry[2] == orig["key"]} == {0, 1}
    for previous, after in zip(wanted, wanted[1:]):
        if not after["native_called"]:
            assert after["stock"] == previous["stock"] and after["orders"] == previous["orders"]
            coverage["domain_unchanged_without_native_call"] += 1
        if after["reply"][0] in (8, 10):
            assert after["journal"] == previous["journal"]
            coverage["conflict_or_expired_journal_frames"] += 1
    coverage["native_reference_invocations"] += sum(row["native_called"] for row in wanted)
    coverage["native_omitted_invocations"] += sum(row["native_called"] for row in omitted)
    coverage["submissions_and_generation_advances"] += len(wanted)
    return wanted, omitted


def audit(root):
    prior = public_ancestry()
    domain = runpy.run_path(str(HERE.parent / "T08-ORDER-COMPOSITION-01/run.py"))
    records = private_read(root, "manifest.json")
    cases = [entry["case"] for entry in records]
    assert len(cases) == len({case["id"] for case in cases}) == 10
    assert Counter((case["axis"], case["starter"]) for case in cases) == dict.fromkeys(product(AXES, STARTERS), 1)
    ledger = sealed_roster(records)
    assert ledger == private_read(root, "frozen-commitments.json")
    first = private_read(root, "observation-first.json")
    second = private_read(root, "observation-second.json")
    assert first == second and first["baseline"] == BASELINE and first["server_sha256"] == prior["server_sha256"]
    pins = first["provider_pins"]
    assert pins["checkout_status"] == "VERIFIED"
    assert all(pins[key] == prior[key] for key in ("stock_ids", "pricing_ids", "checkout_ids", "checkout_call"))
    coverage = Counter()
    expected = {"reference": [], "omitted_policy": []}
    for case in cases:
        wanted, omitted = audit_case(case, domain, coverage)
        expected["reference"].append(wanted)
        expected["omitted_policy"].append(omitted)
    assert first["observations"] == dict.fromkeys(("O0", "O3"), expected)
    return {
        "baseline": BASELINE, "server_sha256": first["server_sha256"],
        "python": first["python"], "rustc": first["rustc"],
        "verified_checkout_with_exact_public_pins": True, "journal_proof": "FINITE_EXECUTION_ONLY",
        "reference_divergences": 0, "matched_native_provider_optimizations": ["O0", "O3"],
        "matching_hash_seed_executions": 2, "participant_trials": 0, "coverage": dict(coverage),
        "inputs_sha256": {name: sha256((HERE / name).read_bytes()).hexdigest()
                          for name in ("case_storage.py", "check.py", "journal.py", "oracle.py", "protocol.json")},
    }, ledger


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=restricted)
    parser.add_argument("--emit", choices=("aggregate", "commitments"))
    args = parser.parse_args()
    public_ancestry()
    if args.private_root:
        try:
            aggregate, commitments = audit(args.private_root)
            if args.emit:
                print(json.dumps(aggregate if args.emit == "aggregate" else commitments, indent=2, sort_keys=True))
            else:
                assert aggregate == json.loads(AGGREGATE.read_bytes())
                assert commitments == json.loads(COMMITMENTS.read_bytes())
        except Exception as error:
            raise SystemExit(f"Private T09 audit failed ({type(error).__name__}). No case details were emitted.") from None
    elif args.emit:
        parser.error("private custody is required to emit")
    else:
        ledger = json.loads(COMMITMENTS.read_bytes())["cases"]
        assert len(ledger) == len({row["sha256"] for row in ledger}) == len({row["id"] for row in ledger}) == 10
        assert all(len(row["sha256"]) == 64 and len(row["id"]) == 24 for row in ledger)
        aggregate = json.loads(AGGREGATE.read_bytes())
        assert aggregate["coverage"]["distinguished_policy_omissions"] == 10
        assert aggregate["coverage"]["replayed_success_starters"] == aggregate["coverage"]["replayed_failure_starters"] == 5
