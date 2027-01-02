"""Replay matched backend evidence and compare preregistered timing preferences."""

import itertools
import json
import math
import platform
import statistics
import subprocess
from collections import Counter, defaultdict
from fractions import Fraction
from pathlib import Path


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
PROFILES = PLAN["profiles"]
WORK = PLAN["workload"]
REFERENCE = PLAN["reference"]
WEIGHTS = PLAN["weights"]
TIE = math.log1p(WEIGHTS["relative_practical_tie"])


def archive(key):
    pin = PLAN["inputs"][key]
    git = ["git", "-C", str(HERE)]
    path = f"{PLAN['baseline']}:{pin['path']}"
    assert subprocess.check_output([*git, "rev-parse", path], text=True).strip() == pin["blob"]
    return json.loads(subprocess.check_output([*git, "cat-file", "blob", pin["blob"]]))


def rounds(label, receipt, boundary):
    workload_key = WORK[f"{boundary}_key"]
    ids = {aliases[boundary]: profile for profile, aliases in PROFILES.items() if aliases[boundary]}
    rows = defaultdict(dict)
    orders = defaultdict(set)
    for sample in receipt["samples"]:
        profile_id = sample["profile"] if boundary == "launch" else sample["mode"]
        profile = ids[profile_id]
        pick = sample[workload_key]
        if boundary == "launch":
            assert sample["cases"] == WORK["cases"]
            assert sample["trace_sha256"] == receipt["oracle_sha256"]
            value = sample["process_ns"]
        else:
            assert sample["process_ns"] > sample["warm_ns"]
            value = sample["warm_ns"]
            orders[pick].add(sample["order"])
        assert isinstance(value, int) and value > 0 and profile not in rows[pick]
        rows[pick][profile] = value
    start = 1 if boundary == "launch" else 0
    count = WORK[f"{boundary}_batches_per_{'replay' if start else 'seed'}"]
    assert sorted(rows) == list(range(start, start + count))
    assert all(set(row) == set(ids.values()) for row in rows.values())
    assert not orders or all(order == set(range(len(ids))) for order in orders.values())
    return {f"{label}/{key}": value for key, value in sorted(rows.items())}


def verify_sources(launch, warm, completion):
    checked = completion["checked"]
    oracle = launch[0]["oracle_sha256"]
    corpus = launch[0]["inputs_sha256"]
    profiles = {alias["launch"] for alias in PROFILES.values()}
    sources = {ledger["source_sha256"] for ledger in launch}
    assert len(sources) == 1
    for ledger in launch:
        assert ledger["oracle_sha256"] == oracle and ledger["inputs_sha256"] == corpus
        assert set(ledger["profiles"]) == profiles
        for profile in profiles:
            control = ledger["diagnostics"][profile]
            assert control["mismatches"] == WORK["changed_reverse_effect_cases"]
            assert control["diagnostic"]["code"] == "OrderedEffectsMismatch"
    for profile in profiles:
        artifact_keys = {"elf", "text", "debug_link", "sidecar_source_map", "finalized",
                         "generated_input_sha256", "trace_sha256", "input_sha256"}
        identities = [{key: value for key, value in ledger["profiles"][profile].items()
                       if key in artifact_keys} for ledger in launch]
        assert identities[0] and identities[0] == identities[1]
    warm_fields = {alias["warm"] for alias in PROFILES.values() if alias["warm"]}
    assert len({ledger["shared_driver_sha256"] for ledger in warm}) == 1
    assert len({ledger["oracle_table_sha256"] for ledger in warm}) == 1
    checksums = set()
    for ledger in warm:
        assert ledger["reference_sha256"] == oracle and ledger["input_sha256"] == corpus
        assert ledger["correctness_cases"] == WORK["cases"]
        assert ledger["timed_calls"] == WORK["warm_calls_per_sample"]
        assert set(ledger["negative_controls"]) == warm_fields
        assert set(ledger["negative_controls"].values()) == {WORK["changed_reverse_effect_cases"]}
        checksums.update((sample["timed_sum"], sample["warmup_sum"]) for sample in ledger["samples"])
    assert len(checksums) == 1
    for profile in warm_fields:
        assert len({tuple(ledger["artifacts"][profile]["file_sha256"]) for ledger in warm}) == 1
    guest = checked["guest"]["warm_common_driver"]
    assert set(guest) == profiles
    assert all(item["samples"] == 2 for item in guest.values())
    assert checked["guest"]["calls_per_sample"] == WORK["warm_calls_per_sample"]
    return checked


def summary(blocks):
    result = {}
    profiles = sorted(next(iter(blocks.values())))
    for profile in profiles:
        pairs = [(row[profile], row[REFERENCE]) for row in blocks.values()]
        ratios = [numerator / denominator for numerator, denominator in pairs]
        exact = sorted(Fraction(numerator, denominator) for numerator, denominator in pairs)
        mid = len(exact) // 2
        center = (exact[mid] + exact[~mid]) / 2 if not len(exact) % 2 else exact[mid]
        median = statistics.median(ratios)
        assert math.isclose(median, float(center), abs_tol=1e-15, rel_tol=0)
        counts = {key: sum(operation(a, b) for a, b in pairs) for key, operation in {
            "wins": int.__lt__, "ties": int.__eq__, "losses": int.__gt__,
        }.items()}
        assert list(counts.values()) == [sum(value < 1 for value in ratios), ratios.count(1),
                                           sum(value > 1 for value in ratios)]
        assert sum(counts.values()) == len(pairs)
        result[profile] = {
            "median_ratio": median, "min_ratio": min(ratios), "max_ratio": max(ratios),
            "samples": len(pairs), **counts, "median_ns": statistics.median(a for a, _ in pairs)
        }
    return result


def summarize_cohort(named_blocks):
    pooled = {}
    for blocks in named_blocks.values():
        assert set(blocks).isdisjoint(pooled)
        pooled.update(blocks)
    by_replay = {name: summary(blocks) for name, blocks in named_blocks.items()}
    return pooled, {"pooled": summary(pooled), "by_replay": by_replay}


def score_intervals(launch, warm, names, launch_weight, product_weight):
    missing = tuple(math.log(bound) for bound in WEIGHTS["illustrative_missing_ratio_bounds"])
    intervals = {}
    for name in names:
        launch_term = math.log(launch[name]["median_ratio"])
        observed_warm = warm.get(name)
        if observed_warm:
            value = math.log(observed_warm["median_ratio"])
            warm_terms = (value, value)
        else:
            warm_terms = missing
        intervals[name] = tuple(
            (1 - product_weight) * (launch_weight * launch_term + (1 - launch_weight) * warm_term)
            + product_weight * product_term for warm_term, product_term in zip(warm_terms, missing)
        )
    return intervals


def leading_tier(scores):
    return {name for name, score in scores.items() if score <= min(scores.values()) + TIE}


def tier_limits(intervals):
    names = list(intervals)
    # Independent endpoint enumeration gives possible and certain membership.
    tiers = [leading_tier(dict(zip(names, corners))) for corners in itertools.product(*intervals.values())]
    possible, guaranteed = set.union(*tiers), set.intersection(*tiers)
    for name, (lower, upper) in intervals.items():
        others = [limits for candidate, limits in intervals.items() if candidate != name]
        assert (name in possible) == (lower <= min(limit[1] for limit in others) + TIE)
        assert (name in guaranteed) == (upper <= min(limit[0] for limit in others) + TIE)
    return {"possible": sorted(possible), "guaranteed": sorted(guaranteed)}


def policy_results(launch, warm):
    measured = sorted(warm)
    all_names = sorted(launch)
    result = {}
    for weight in WEIGHTS["launch_fraction"]:
        modes = tier_limits(score_intervals(launch, warm, measured, weight, 0))
        all_six = {
            str(missing): tier_limits(score_intervals(launch, warm, all_names, weight, missing))
            for missing in WEIGHTS["unknown_product_fraction"]
        }
        result[str(weight)] = {"measured_subset": modes, "all_profiles": all_six}
    return result


def robustness(launch_blocks, warm_blocks, launch, warm):
    variations = []
    for key in launch_blocks:
        variations.append((summary({k: row for k, row in launch_blocks.items() if k != key}), warm))
    for key in warm_blocks:
        variations.append((launch, summary({k: row for k, row in warm_blocks.items() if k != key})))
    results = {}
    for weight in WEIGHTS["launch_fraction"]:
        counts = Counter()
        for short, sustained in variations:
            intervals = score_intervals(short, sustained, sorted(sustained), weight, 0)
            tier = leading_tier({name: pair[0] for name, pair in intervals.items()})
            counts[" / ".join(sorted(tier))] += 1
        results[str(weight)] = dict(sorted(counts.items()))
    return results


def main():
    launch = {key: archive(key) for key in ("launch_first", "launch_replay")}
    warm = {key: archive(key) for key in ("warm_37", "warm_91")}
    portability = verify_sources(list(launch.values()), list(warm.values()), archive("completion"))
    launch_blocks, launches = summarize_cohort({key: rounds(key, value, "launch") for key, value in launch.items()})
    warm_blocks, warm_runs = summarize_cohort({key: rounds(key, value, "warm") for key, value in warm.items()})
    for boundary, analyzed in [("whole_process", launches), ("warm_common_driver", warm_runs)]:
        for name, values in analyzed["pooled"].items():
            archived = portability["native"][boundary][PROFILES[name]["launch"]]
            assert values["median_ns"] == archived["median_ns"] and values["samples"] == archived["samples"]
    return {
        "baseline": PLAN["baseline"], "python": platform.python_version(),
        "coverage": {
            "fresh_process_samples": sum(map(len, launch_blocks.values())), "launch_paired_blocks": len(launch_blocks),
            "warm_samples": sum(map(len, warm_blocks.values())), "warm_paired_blocks": len(warm_blocks),
            "native_correctness_eligible": sorted(PROFILES), "aarch64_emulated_correctness_eligible": sorted(PROFILES),
            "aarch64_physical_eligible": None,
        },
        "scope": {"launch_field": "process_ns", "warm_field": "warm_ns", "aggregate_units": "ns per entire sample"},
        "launch": launches, "warm": warm_runs,
        "policy": policy_results(launches["pooled"], warm_runs["pooled"]),
        "leave_one_block_tiers_measured_subset": robustness(launch_blocks, warm_blocks, launches["pooled"], warm_runs["pooled"]),
    }


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))
