"""Independently reconcile the exact action history and measured request costs."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
from statistics import median


CASES = (
    "cold", "baseline_prime", "baseline_repeat", "changed_premise",
    "edited_repeat", "incomplete_header",
)


def analyze(raw):
    assert raw["timing_unit"] == "ns" and raw["order_seed"] == 402
    rows = raw["pairs"]
    assert [pair["pair"] for pair in rows] == [1, 2, 3]
    assert {tuple(pair["route_order"]) for pair in rows} == {
        ("cold", "candidate"), ("candidate", "cold"),
    }
    counts = {case: 0 for case in CASES}
    observed = {case: [] for case in CASES}
    artifact_cases = set()
    decisions = {
        "cold": ("independent-clean", 1), "baseline_prime": ("empty", 1),
        "baseline_repeat": ("exact-hit", 0), "changed_premise": ("different-premise", 1),
        "edited_repeat": ("exact-hit", 0), "incomplete_header": ("incomplete-output", 1),
    }
    verdicts = {
        "cold": (0, 3), "baseline_prime": (0, 3), "baseline_repeat": (3, 0),
        "changed_premise": (1, 2), "edited_repeat": (3, 0), "incomplete_header": (3, 0),
    }
    for row in rows:
        items = {"cold": row["cold"], **row["candidate"]}
        assert set(items) == set(CASES)
        assert (row["weak_normal_verification"], row["weak_normal_publication"]) == ("UNKNOWN", "VerificationFailed")
        assert items["baseline_prime"]["action_key"] == items["baseline_repeat"]["action_key"]
        new_key = items["cold"]["action_key"]
        for label in ("changed_premise", "edited_repeat", "incomplete_header"):
            assert items[label]["action_key"] == new_key
        before, after = items["baseline_prime"]["action"], items["cold"]["action"]
        assert before["consumer_snapshot"] != after["consumer_snapshot"]
        assert before["dependency"]["snapshot"] != after["dependency"]["snapshot"]
        original, edited = before["exact_call_edge"], after["exact_call_edge"]
        assert original["callee_impl_hash"] == edited["callee_impl_hash"]
        assert original["caller_impl_hash"] != edited["caller_impl_hash"]
        assert original["required_contract_hash"] != edited["required_contract_hash"]
        assert before["checked_query"] != after["checked_query"]
        sources = {label: items[label]["compiler"][0]["source_sha256"]
                   for label in ("baseline_prime", "changed_premise", "cold", "incomplete_header")}
        assert sources["baseline_prime"] != sources["cold"]
        assert sources["cold"] == sources["changed_premise"] == sources["incomplete_header"]
        for label, item in items.items():
            measured_ns = item["timing_ns"]
            assert measured_ns["verification"] + measured_ns["lookup_or_build"] == measured_ns["total"]
            assert all(type(value) is int and value > 0 for value in measured_ns.values())
            assert item["normal_verification_status"] == "VERIFIED" and item["observed_c_result"] == 41
            assert item["action_key"] == sha256(json.dumps(
                item["action"], sort_keys=True, separators=(",", ":"),
            ).encode()).hexdigest()
            digest_fields = tuple(sorted((role, info["sha256"], info["bytes"])
                                         for role, info in item["full_artifacts"].items()))
            assert {role for role, _, _ in digest_fields} == {"artifact", "header"}
            artifact_cases.add(digest_fields)
            assert (item["decision"], len(item["compiler"])) == decisions[label]
            counters = item["verification_counters"]["verdicts"]
            assert (counters["hits"], counters["misses"]) == verdicts[label]
            counts[label] += len(item["compiler"])
            observed[label].append(measured_ns)
    assert len(artifact_cases) == 1
    per_case = {}
    for label, times in observed.items():
        per_case[label] = {
            phase: {"median": median(sample[phase] for sample in times),
                    "min": min(sample[phase] for sample in times),
                    "max": max(sample[phase] for sample in times)}
            for phase in ("verification", "lookup_or_build", "total")
        }
    deltas = {
        label: [candidate["total"] - clean["total"] for candidate, clean
                in zip(observed[label], observed["cold"], strict=True)]
        for label in ("changed_premise", "edited_repeat")
    }
    return {
        "normal_verified_requests": len(rows) * len(CASES),
        "ordinary_compile_invocations": sum(counts.values()),
        "skipped_native_compiler_actions": len(rows) * 2,
        "native_compiler_actions_by_case": counts,
        "verifier_verdict_hits_and_misses_per_request": verdicts,
        "timing_unit": "ns",
        "timing_summary": per_case,
        "exact_complete_deliverable_identities": list(artifact_cases)[0],
        "paired_ns_delta_against_cold": deltas,
        "paired_median_ns_delta_against_cold": {label: median(items) for label, items in deltas.items()},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("--repeat", type=Path)
    args = parser.parse_args()
    result = analyze(json.loads(args.raw.read_bytes()))
    if args.repeat is not None:
        other = analyze(json.loads(args.repeat.read_bytes()))
        fields = ("normal_verified_requests", "ordinary_compile_invocations",
                  "skipped_native_compiler_actions", "native_compiler_actions_by_case",
                  "verifier_verdict_hits_and_misses_per_request", "exact_complete_deliverable_identities")
        assert all(result[name] == other[name] for name in fields)
        result["independent_replay_functional_counts_match"] = True
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    assert __debug__
    main()
