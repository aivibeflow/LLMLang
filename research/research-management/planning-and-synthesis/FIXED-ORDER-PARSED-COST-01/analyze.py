"""Verify the paired benchmark records and compute bounded sensitivity summaries."""

import argparse
from collections import Counter
from hashlib import sha256
from itertools import combinations, permutations
import json
from math import log
from pathlib import Path
from statistics import median


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
ROUTES = tuple(PROTOCOL["workload"]["fixed_routes"])
BOUNDARIES = PROTOCOL["measurement"]["boundaries"]
SCORING = PROTOCOL["scoring"]
ANCHOR = SCORING["anchor"].partition(",")[0]


def describe(values):
    """Retain exact observed extremes and descriptive paired midpoint."""
    return {"median": median(values), "min": min(values), "max": max(values)}


def validate(raw):
    """Check sequence coverage, schema, balance and separation of allocation tracing."""
    seed = raw["hash_seed"]
    assert seed in PROTOCOL["measurement"]["hash_seeds"]
    assert raw["source_revision"] == PROTOCOL["source_revision"]
    assert raw["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert raw["scope"]["case_count"] == PROTOCOL["workload"]["cases"]
    assert raw["scope"]["checked_packets"] == 768 * len(ROUTES)
    assert raw["scope"]["actor_order_projections_checked"] == raw["scope"]["actor_omitted_schedule_refusals_archived"] == 768
    assert raw["pinned_cpu"] in raw["available_cpus"]
    expected = []
    for kind, pass_count in (("clock", 2), ("heap", 1)):
        for repetition in range(pass_count):
            borders = BOUNDARIES if ((seed == 91) + repetition) % 2 == 0 else BOUNDARIES[::-1]
            expected.extend((kind, repetition, block, boundary, order)
                            for block, order in enumerate(permutations(ROUTES)) for boundary in borders)
    actual = [(row["kind"], row["repetition"], row["block"], row["boundary"], tuple(row["order"]))
              for row in raw["blocks"]]
    assert expected == actual
    for row in raw["blocks"]:
        assert row["samples"].keys() == set(ROUTES)
        metrics = {"cpu_ns", "wall_ns"} if row["kind"] == "clock" else {"traced_peak_delta_bytes"}
        assert all(entry.keys() == metrics and all(type(n) is int and n > 0 for n in entry.values())
                   for entry in row["samples"].values())


def sensitivity(benchmark):
    """Score a predeclared grid and report explicit bounds for each unavailable axis mass."""
    tolerance = log(SCORING["practical_tie_ratio"])
    missing_span = log(1.25)
    weighted = {}
    for cpu_weight in SCORING["cpu_weights"]:
        scores = {
            route: -(cpu_weight * log(data["paired_cpu_ratio"]["median"]) +
                     (1 - cpu_weight) * log(data["paired_peak_ratio"]["median"]))
            for route, data in benchmark.items()
        }
        leaders = [route for route, score in scores.items() if max(scores.values()) - score <= tolerance]
        missing = {}
        for mass in SCORING["missing_weights"]:
            intervals = {}
            for a, b in combinations(ROUTES, 2):
                center = (1 - mass) * (scores[a] - scores[b])
                intervals[a + "/" + b] = [center - mass * missing_span, center + mass * missing_span]
            # Missing utility can independently move each route by half the declared pairwise bound.
            potential = [route for route, score in scores.items()
                         if (1 - mass) * (max(scores.values()) - score) <= tolerance + mass * missing_span]
            missing[str(mass)] = {"possible_leaders": potential, "pairwise_gap_intervals": intervals}
        weighted[str(cpu_weight)] = {"measured_scores": scores, "measured_leaders_allowing_tie": leaders,
                                     "missing_dimension": missing}
    return weighted


def analyze_run(raw):
    """Summarize each boundary independently and preserve the denominator and sample ranges."""
    by_boundary = {}
    for boundary in BOUNDARIES:
        clock = [row["samples"] for row in raw["blocks"] if row["boundary"] == boundary and row["kind"] == "clock"]
        memory = [row["samples"] for row in raw["blocks"] if row["boundary"] == boundary and row["kind"] == "heap"]
        benchmark = {}
        for route in ROUTES:
            benchmark[route] = {
                "cpu_ns_per_case": describe([row[route]["cpu_ns"] / raw["scope"]["case_count"] for row in clock]),
                "wall_ns_per_case": describe([row[route]["wall_ns"] / raw["scope"]["case_count"] for row in clock]),
                "traced_peak_delta_bytes_per_sweep": describe([row[route]["traced_peak_delta_bytes"] for row in memory]),
                "paired_cpu_ratio": describe([row[route]["cpu_ns"] / row[ANCHOR]["cpu_ns"] for row in clock]),
                "paired_wall_ratio": describe([row[route]["wall_ns"] / row[ANCHOR]["wall_ns"] for row in clock]),
                "paired_peak_ratio": describe([row[route]["traced_peak_delta_bytes"] /
                                               row[ANCHOR]["traced_peak_delta_bytes"] for row in memory]),
            }
        by_boundary[boundary] = {"clock_sweeps_per_route": len(clock), "peak_sweeps_per_route": len(memory),
                                 "routes": benchmark, "sensitivity": sensitivity(benchmark)}
    return by_boundary


def main():
    """Compare two controlled raw repeats and emit machine-readable analysis."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", nargs=2, type=Path)
    options = parser.parse_args()
    raws = [json.loads(path.read_text()) for path in options.raw]
    for raw in raws:
        validate(raw)
    assert {raw["hash_seed"] for raw in raws} == set(PROTOCOL["measurement"]["hash_seeds"])
    common = {key: value for key, value in raws[0].items() if key not in {"hash_seed", "blocks"}}
    assert all(raw[key] == value for raw in raws for key, value in common.items())
    repetitions = {str(raw["hash_seed"]): analyze_run(raw) for raw in raws}
    sets = Counter(
        ",".join(case["measured_leaders_allowing_tie"])
        for run in repetitions.values() for boundary in run.values() for case in boundary["sensitivity"].values()
    )
    print(json.dumps({"common": common, "replays": repetitions, "measured_leader_set_counts": dict(sets)},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
