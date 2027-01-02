"""Check the archived experiment and regenerate the latency figure."""

import argparse
from collections import Counter
import json
from math import ceil
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
SCENARIOS = {
    "ordinary": ("Initial publication", "published", "published"),
    "interrupted": ("Recovery after process exit", "recovered", "recovered"),
    "stale": ("Initial request with stale parent", "refused", "refused"),
    "interrupted_then_advanced": ("Recovery after head moves", "unresolved", "recovered"),
}
STRATEGIES = {"branch": ("Branch", "#174f8a"), "branch_and_receipt": ("Branch + receipt", "#a03122")}


def recompute(data):
    """Reconstruct outcomes and sample sizes independently from the raw observations."""
    target = data["producer_inputs"]["target"]["commit"]
    contender = data["producer_inputs"]["competitor"]
    expected_from = data["producer_inputs"]["predecessor"]["commit"]
    observed_pairs = Counter()
    samples = {(case, strategy): [] for case in SCENARIOS for strategy in STRATEGIES}
    statuses = Counter()
    for observation in data["rows"]:
        case = observation["case"]
        strategy = observation["strategy"]
        bucket = (case, strategy)
        status = dict(zip(STRATEGIES, SCENARIOS[case][1:], strict=True))[strategy]
        assert observation["reply"]["disposition"] == status
        expected_commit = target if status in {"published", "recovered"} else None
        assert observation["reply"]["commit"] == expected_commit
        final = contender if case in {"stale", "interrupted_then_advanced"} else target
        receipt = target if strategy == "branch_and_receipt" and case != "stale" else None
        assert observation["after"] == {"head": final, "receipt": receipt}
        if case.startswith("interrupted"):
            assert observation["cut"] == {"head": target, "receipt": receipt, "process_exit": 74, "reply_bytes": 0}
            assert observation["request"] == "recover"
            assert observation["after"] == observation["before"]
        else:
            assert observation["cut"] is None and observation["request"] == "publish"
            assert observation["before"] == {"head": contender if case == "stale" else expected_from,
                                             "receipt": None}
        assert observation["elapsed_ns"] > 0
        pair = observation["pair"]
        assert observation["warmup"] == (pair == 0)
        observed_pairs[(*bucket, pair)] += 1
        if pair:
            samples[bucket].append(observation["elapsed_ns"] / 1_000_000)
            statuses[status] += 1
    assert observed_pairs == Counter({(*bucket, pair): 1 for bucket in samples for pair in range(4)})
    assert sum(statuses.values()) == 24
    for index, case in enumerate(SCENARIOS):
        for pair in range(4):
            observed_order = [row["strategy"] for row in data["rows"]
                              if row["case"] == case and row["pair"] == pair]
            assert observed_order == (list(STRATEGIES) if (pair + index) % 2 == 0
                                      else list(reversed(STRATEGIES)))
    imports = data["imports"]
    target_package = data["producer_inputs"]["packages"]["provider43"]
    predecessor_package = data["producer_inputs"]["packages"]["provider42"]
    assert target_package["artifact"]["version"] != predecessor_package["artifact"]["version"]
    assert len(target_package["files"]) == 47
    assert all(entry["import_status"] == "unchecked" and entry["observed"] == target_package["artifact"]
               for entry in imports.values())
    assert set(imports) == set(STRATEGIES)
    return samples, dict(sorted(statuses.items()))


def compare_replay(original, replay):
    """Compare stable source and package facts across distinct author runs."""
    _, original_dispositions = recompute(original)
    _, replay_dispositions = recompute(replay)
    assert original_dispositions == replay_dispositions
    assert (original["python_hash_seed"], replay["python_hash_seed"]) == ("37", "91")
    for field in ("baseline", "source_sha256", "server", "git", "python", "solver_tools"):
        assert original[field] == replay[field]
    for version in ("provider42", "provider43"):
        left, right = (entry["producer_inputs"]["packages"][version] for entry in (original, replay))
        assert left["files"].keys() == right["files"].keys()
        variation = {name for name, fingerprint in left["files"].items() if right["files"][name] != fingerprint}
        assert variation == {"package.json", "verification_runs.dump", "verification_runs.index.json",
                             "verification_runs.json"}
        assert left["artifact"]["snapshot"] != right["artifact"]["snapshot"]
        left_runs, right_runs = (sorted((run["obligation"], run["remaining_record_sha256"])
                                        for run in entry["artifact"]["verification_runs"])
                                 for entry in (left, right))
        assert left_runs == right_runs
        for field in ("version", "selected", "selected_body", "caller_body", "edge"):
            assert left["artifact"][field] == right["artifact"][field]
    assert original["producer_inputs"]["incompatible_retarget"] == replay["producer_inputs"]["incompatible_retarget"]


def svg(samples):
    """Plot individual timings on a common millisecond scale."""
    limit = max(10, ceil(max(max(values) for values in samples.values()) / 10) * 10)
    left, width = 298, 420
    lines = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 754 312" role="img">',
        '<title>Local Git request latency, three measured processes per strategy and scenario</title>',
        '<rect width="754" height="312" fill="white"/>',
        '<g fill="#202020" font-size="14" font-family="sans-serif">',
        '<text x="27" y="29" font-size="18">Local Git request latency (ms)</text>',
    ]
    for step in range(6):
        tick = step * limit / 5
        x = left + width * step / 5
        lines.extend([f'<path d="M{x} 53 V263" stroke="#dddddd"/>',
                      f'<text x="{x}" y="283" text-anchor="middle">{tick:g}</text>'])
    for index, (strategy, (label, color)) in enumerate(STRATEGIES.items()):
        x = left + index * 123
        lines.append(f'<text x="{x}" y="304" fill="{color}">{label.replace("&", "&amp;")}</text>')
    for index, (case, (label, _, _)) in enumerate(SCENARIOS.items()):
        middle = 79 + index * 52
        lines.append(f'<text x="27" y="{middle + 5}">{label}</text>')
        for offset, (strategy, (_, color)) in enumerate(STRATEGIES.items()):
            y = middle - 7 + offset * 14
            for sample_index, value in enumerate(samples[case, strategy]):
                x = left + width * value / limit
                dot = y + (sample_index - 1) * 3
                if strategy == "branch":
                    lines.append(f'<circle cx="{x:.2f}" cy="{dot}" r="3.5" fill="{color}"/>')
                else:
                    lines.append(f'<rect x="{x - 3.5:.2f}" y="{dot - 3.5}" width="7" height="7" fill="{color}"/>')
    return "\n".join([*lines, "</g>", "</svg>", ""])


def main():
    """Render the figure and print medians with observed extrema."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, default=HERE / "evidence.json")
    parser.add_argument("--output", type=Path, default=HERE / "latency.svg")
    parser.add_argument("--replay", type=Path)
    args = parser.parse_args()
    data = json.loads(args.input.read_text())
    samples, statuses = recompute(data)
    if args.replay:
        compare_replay(data, json.loads(args.replay.read_text()))
    print(json.dumps({"dispositions": statuses, "timings_ms": [
        {"scenario": case, "strategy": strategy, "n": len(values),
         "min": round(min(values), 2), "median": round(median(values), 2), "max": round(max(values), 2)}
        for (case, strategy), values in samples.items()
    ]}, indent=2))
    args.output.write_text(svg(samples))


if __name__ == "__main__":
    main()
