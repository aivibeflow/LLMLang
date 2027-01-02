"""Reconstruct the exact POB-020 SC histories and check admitted evidence."""

import argparse
from collections import Counter
from itertools import combinations
import json
from pathlib import Path
import re


THREADS = ("worker", "parent")
KINDS = {"reference": ("load", "fetch_add", "load"),
         "alternative": ("fetch_add", "fence", "load"),
         "mutation": ("load", "store", "load")}
PINS = {"reference": {"atomic_load_i64", "atomic_fetch_add_i64"},
        "alternative": {"atomic_fetch_add_i64", "atomic_fence", "atomic_load_i64"},
        "mutation": {"atomic_load_i64", "atomic_store_i64"}}
SCOPES = {"reference": "reference", "alternative": "alternative", "mutation": "mutation",
          "no_start_failure": "reference", "truthful_mutation": "mutation"}


def schedules(width):
    """Enumerate every order-preserving shuffle of two length-width threads."""
    for positions in combinations(range(width * 2), width):
        next_slot = dict.fromkeys(THREADS, 0)
        trace = []
        for index in range(width * 2):
            thread = "worker" if index in positions else "parent"
            trace.append((thread, next_slot[thread]))
            next_slot[thread] += 1
        yield trace


def event_name(thread, slot, kind):
    """Bind the independent trace to the actual extractor's event names."""
    return f"{thread}:" + ("after" if slot == 2 else "before" if kind == "load" else str(slot))


def execution(variant):
    """Construct expected job shape independent of the saved execution record."""
    threads = []
    for thread in THREADS:
        events = []
        for slot, kind in enumerate(KINDS[variant]):
            event = {"kind": kind, "name": event_name(thread, slot, kind), "order": "seq_cst"}
            if kind != "fence":
                event["location"] = "counter"
            if kind == "fetch_add":
                event["value"] = 1
            if kind == "store":
                event["value"] = {"read": thread + ":before", "add": 1}
            events.append(event)
        threads.append(events)
    return {"threads": threads, "locations": {"counter": 0}, "start_failure_result": -1,
            "result": {"op": "add", "left": {"op": "multiply", "left": {"constant": 4},
                                             "right": {"read": "worker:after"}},
                       "right": {"read": "parent:after"}}}


def simulate(variant, schedule):
    """Use the sequentially consistent last write for each read."""
    counter, previous = 0, "init:counter"
    order, rf, observations, writes, completed = [], {}, {}, [previous], set()
    for thread, slot in schedule:
        kind = KINDS[variant][slot]
        name = event_name(thread, slot, kind)
        order.append(name)
        if kind in ("load", "fetch_add"):
            rf[name] = previous
            observations[name] = counter
        if kind in ("store", "fetch_add"):
            counter = (observations[thread + ":before"] if kind == "store" else counter) + 1
            writes.append(name)
            previous = name
        if slot == 1:
            completed.add(thread)
    assert len(completed) == 2
    row = {"order": order, "rf": rf, "observations": observations, "writes": writes,
           "completed": len(completed), "counter": counter}
    if len(schedule) == 6:
        worker, parent = (observations[thread + ":after"] for thread in THREADS)
        assert max(worker, parent) == counter
        row["packet"] = 4 * worker + parent
        row["unobserved_schedule"] = [event_name(thread, slot, KINDS[variant][slot])
                                      for thread, slot in schedule if slot < 2]
    return row


def audit_proof(raw, variant, label, rows, known_pins):
    """Compare actual ordinary roles, primitive pins, and counterexamples."""
    lookup = {tuple(row["order"]): row for row in rows}
    allowed = sorted({-1, *(row["packet"] for row in rows)})
    subject, proof = raw["subject"], raw["proof"]
    checked, proved = ("REJECTED", "REJECTED") if label in ("mutation", "no_start_failure") else (
        "VERIFIED", "PROVED_UNDER_ASSUMPTION")
    assert raw["gate"] == ("published" if checked == "VERIFIED" else "VerificationFailed")
    assert proof["status"] == ("PARTIALLY_VERIFIED" if checked == "VERIFIED" else checked)
    kinds = {"body_conformance", "public_refinement"}
    assert {job["kind"] for job in proof["sequence"]} == kinds
    assert {run["obligation"]["kind"] for run in proof["runs"]} == kinds
    for run in proof["runs"]:
        obligation = run["obligation"]
        assert run["status"] == proved and obligation["caller_impl_hash"] == subject["implementation"]
        if obligation["kind"] == "public_refinement":
            assert obligation["public_contract_hash"] == subject["contract"]
    for job in proof["sequence"]:
        assert job["model"] == "llmlang.adr-052.bounded.v1" and job["status"] == checked
        assert job["implementation_hash"] == subject["implementation"] and job["contract_hash"] == subject["contract"]
        assert job["rules"] == [{"predicate": subject["predicate"], "rule_hash": subject["rule"]}]
        assert job["execution"] == execution(variant)
        assert job["target"] == {"arch": "x86_64", "os": "linux"} and job["possible_results"] == allowed
        assumptions = job["primitive_assumptions"]
        expected = PINS[variant] | {"atomic_new_i64", "thread_run_scoped_i64"}
        assert {item["primitive"] for item in assumptions} == {"builtin__" + key for key in expected}
        for pin in assumptions:
            assert re.fullmatch(r"[0-9a-f]{64}", pin["implementation_hash"])
            assert all(re.fullmatch(r"sha256:[0-9a-f]{64}", pin[key])
                       for key in ("contract_hash", "runtime_digest"))
            assert known_pins.setdefault(pin["primitive"], pin) == pin
        if label == "mutation":
            witness = job["witness"]
            row = lookup[tuple(witness["sc"])]
            assert dict(witness["rf"]) == row["rf"]
            assert dict(witness["observations"]) == row["observations"]
            assert dict(witness["mo"]) == {"counter": row["writes"]}
            assert not witness["races"]
            assert job["result"] == row["packet"] == 5 and row["counter"] == 1
        if label == "no_start_failure":
            assert job["result"] == -1 and job["witness"] == {"kind": "thread_start_failure"}
    failures = proof["failures"]
    if checked == "VERIFIED":
        assert not failures
    else:
        assert len(failures) == len(kinds)
        assert all(item["kind"] == "concurrent-result-domain" and item["evidence"] in proof["sequence"]
                   for item in failures)
    return {"result_domain": allowed, "ordinary_status": proof["status"], "persisted_status": proved,
            "gate": raw["gate"]}


def audit(raw):
    """Independently validate coverage and correlate the native sample separately."""
    histories = {}
    for variant in KINDS:
        base = [simulate(variant, trace) for trace in schedules(2)]
        extended = [simulate(variant, trace) for trace in schedules(3)]
        assert len(base) == 6 and len(extended) == 20
        assert {tuple(row["order"]) for row in base} == {tuple(row["unobserved_schedule"]) for row in extended}
        assert all(row["completed"] == 2 for row in base + extended)
        actual_base = sum(row["counter"] != 2 for row in base)
        expected = 4 if variant == "mutation" else 0
        assert actual_base == expected
        histories[variant] = {"base": base, "extended": extended,
                              "base_lost": actual_base, "extended_lost": sum(row["counter"] != 2 for row in extended)}
    known_pins = {}
    proofs = {label: audit_proof(raw["proof"][label], variant, label,
                                histories[variant]["extended"], known_pins) for label, variant in SCOPES.items()}
    assert raw["proof"]["mutation"]["subject"]["body"] == raw["proof"]["truthful_mutation"]["subject"]["body"]
    assert raw["proof"]["mutation"]["subject"]["contract"] != raw["proof"]["truthful_mutation"]["subject"]["contract"]
    native = {}
    for label, observations in raw["native"].items():
        native[label] = {}
        for mode, observation in observations.items():
            values = observation["samples"]
            assert len(values) == 64 and set(values) <= set(proofs[label]["result_domain"])
            assert observation["verification_status"] == "unchecked"
            native[label][mode] = {"count": len(values), "packets": Counter(values)}
    return {"histories": histories, "proof": proofs, "primitives": known_pins, "native": native}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    args = parser.parse_args()
    print(json.dumps(audit(json.loads(args.receipt.read_bytes())), indent=2, sort_keys=True))
