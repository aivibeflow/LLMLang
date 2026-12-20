"""Independently recompute the fixed-order effects and exact catalog comparison."""

import argparse
from collections import Counter
from gzip import decompress
from hashlib import sha256
from itertools import product
import json
from pathlib import Path


CORPUS = "research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01/evidence.json"
PROFILES = ("C1", "C2", "C3", "C4")
ROUTES = ("pure", "linear_owner", "actor", "handler")
EFFECTS = {"request_cancel": "cancel", "update": "write", "settle": "settle"}
PRIMITIVES = {"is_cancelled", "has_grant", "can_update", "request_cancel", "update", "settle"}


def digest(value):
    """Reconstruct the study's deterministic public input address."""
    return sha256(json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest()


def oracle(row, order):
    """Directly derive consumed primitive scope and pending owners for the public fixture."""
    balance = row["balance"]
    pending, cancelled, events = set("ab"), set(), []
    for role in order:
        if role == "x":
            events.append(("request_cancel", row["target"]))
            if row["target"] in pending:
                cancelled.add(row["target"])
            continue
        events.append(("is_cancelled", role))
        if role not in cancelled:
            events.append(("has_grant", role))
            if role in row["grants"]:
                events.append(("can_update", role))
                delta = row["jobs"]["ab".index(role)][0]
                if balance + delta >= 0:
                    balance += delta
                    events.append(("update", role))
        events.append(("settle", role))
        pending.remove(role)
    assert not pending
    return events


def expected_control(row, order, primitive):
    """Check the exact prefix and pending set before first unavailable dispatch."""
    reference = oracle(row, order)
    names = [name for name, _ in reference]
    if primitive not in names:
        return {"disposition": "identical"}
    prefix = reference[:names.index(primitive)]
    return {"disposition": "refused", "prior_dispatches": [name for name, role in prefix],
            "prior_effects": [EFFECTS[name] for name, role in prefix if name in EFFECTS],
            "outstanding": sorted(set("ab") - {role for name, role in prefix if name == "settle"})}


def summarize(checkout, raw):
    """Check categorical outcomes without inferring candidate equivalence."""
    assert raw["static_call_sites"] == 11
    path = checkout / CORPUS
    content = path.read_bytes()
    assert sha256(content).hexdigest() == raw["input_sha256"][CORPUS]
    corpus = json.loads(content)["records"]
    records = {digest({key: val for key, val in row.items() if key != "ordered_trace_digests"}): row for row in corpus}
    assert len(records) == 768 and set(records) == set(raw["subjects"])
    assert raw["fixed_order"] == "axb" and sorted(raw["full_actor_roster"]) == sorted(map("".join, (
        ("a", "b", "x"), ("a", "x", "b"), ("b", "a", "x"), ("b", "x", "a"), ("x", "a", "b"), ("x", "b", "a"),
    )))
    counts = {op: Counter(refused=0, unused_identical=0, preceding_write=0, preceding_settlement=0)
              for op in PRIMITIVES}
    for key, commands in raw["effect_controls"].items():
        assert set(commands) == PRIMITIVES
        for omitted, outcomes in commands.items():
            assert set(outcomes) == set(ROUTES)
            assert all(outcomes[route] == {"disposition": "identical"} for route in ROUTES[:3])
            actual = outcomes["handler"]
            expected = expected_control(records[key], raw["fixed_order"], omitted)
            assert actual == expected, (key, omitted, actual, expected)
            if actual["disposition"] == "refused":
                counts[omitted].update({"refused": 1, "preceding_write": "write" in actual["prior_effects"],
                                        "preceding_settlement": "settle" in actual["prior_effects"]})
            else:
                counts[omitted].update({"unused_identical": 1})
    ledger = raw["publication"]
    expected_selections = {}
    controls = Counter()
    assert len(ledger["packet_cases"]) == len(raw["selected_strata"]) == 48
    assert {row["subject"] for row in ledger["packet_cases"]} == raw["selected_strata"].keys()
    for row in ledger["packet_cases"]:
        assert all(row["trees"][profile] and row["actions"][profile] for profile in PROFILES)
        assert len(set(row["trees"].values())) == len(set(row["actions"].values())) == 4
        assert {(match["recipient"], match["donor"]) for match in row["matching"]} == set(product(PROFILES, repeat=2))
        for match in row["matching"]:
            recipient, donor = match["recipient"], match["donor"]
            identical = recipient == donor
            assert match["same_fixed_view"]
            assert match["same_full_schedule_views"] == (identical or "C3" not in (recipient, donor))
            assert match["outcome"] == ("already-selected" if identical else "profile")
            controls["same-profile repeats" if identical else "cross-profile refusals"] += 1
            if not identical and match["same_full_schedule_views"]:
                controls["cross-profile refusals despite equal complete schedule views"] += 1
        assert row["retired"] == {profile: "authority" for profile in PROFILES}
        controls["retired generation refusals"] += len(row["retired"])
        expected_selections.update({row["subject"] + "/" + profile: tree for profile, tree in row["trees"].items()})
    assert ledger["retained_selection_rows"] == [[subject, tree, 1] for subject, tree in sorted(expected_selections.items())]
    history = {subject: tree for subject, parent, tree, generation in ledger["retained_history_rows"]
               if parent is None and generation == 1}
    assert len(history) == len(ledger["retained_history_rows"]) and history == expected_selections
    return {"cases": len(records), "parsed_type_control": raw["typed_negative"],
            "base_observations": len(records) * 9,
            "handler_omission_checks": len(records) * len(PRIMITIVES),
            "unchanged_other_profile_observations_on_omission": len(records) * len(PRIMITIVES) * 3,
            "handler_by_missing_primitive": counts, "publication_case_count": len(raw["selected_strata"]),
            "local_matched_publications": len(expected_selections), "local_gate_controls": dict(controls)}


def main():
    """Check the entire per-case evidence and the stable summaries for each seed."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("replays", nargs="+", type=Path)
    args = parser.parse_args()
    results = []
    for path in args.replays:
        material = path.read_bytes()
        results.append(summarize(args.checkout, json.loads(decompress(material) if path.suffix == ".gz" else material)))
    assert all(result == results[0] for result in results[1:])
    print(json.dumps(results[0], indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
