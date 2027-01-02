"""Recount paired edit outcomes, family sensitivity and local resource costs."""
import argparse
from itertools import combinations, product
import json
from pathlib import Path
from statistics import median


def read(path):
    return json.loads(path.read_bytes())


def acceptance(data, task_specs, profiles):
    observed = data["rows"]
    allowed_tasks = [task for task in task_specs if task["target"] is not None]
    unsupported = [task for task in task_specs if task["target"] is None]
    expected_families = sorted({task["family"] for task in allowed_tasks})
    result = {}
    pairs = {}
    for profile in profiles:
        rows = [observed[task["id"]][profile] for task in allowed_tasks]
        for row in rows:
            assert (row["retry"] is not None) == (row["first_disposition"] != "accepted")
            assert all(len(call["token_ids"]) <= 256 for call in row["logits"])
            assert sum(call["forwards"] for call in row["logits"]) == row["native_positions"]
        result[profile] = {
            "first": sum(row["first_disposition"] == "accepted" for row in rows),
            "final": sum(row["final_disposition"] == "accepted" for row in rows),
            "repairs": sum(row["retry"] is not None for row in rows),
            "recoveries": sum(row["retry"] is not None and row["final_disposition"] == "accepted" for row in rows),
            "unsupported_first": sum(observed[t["id"]][profile]["first_disposition"] == "unsupported" for t in unsupported),
            "unsupported_final": sum(observed[t["id"]][profile]["final_disposition"] == "unsupported" for t in unsupported),
            "supported_native_positions": sum(row["native_positions"] for row in rows),
            "supported_masked_choices": sum(choice["masked"] for row in rows for choice in row["selected_tokens"]),
            "supported_selected_tokens": sum(len(row["selected_tokens"]) for row in rows),
        }
    for left, right in combinations(profiles, 2):
        pair = {}
        for phase in ("first_disposition", "final_disposition"):
            signals = {task["id"]: (observed[task["id"]][right][phase] == "accepted") -
                       (observed[task["id"]][left][phase] == "accepted") for task in allowed_tasks}
            families = {family: sum(signals[task["id"]] for task in allowed_tasks if task["family"] == family) /
                        sum(task["family"] == family for task in allowed_tasks) for family in expected_families}
            samples = [sum(draw) / len(draw) for draw in product(families.values(), repeat=len(families))]
            pair[phase] = {"differences": signals, "family_block_differences": families,
                           "empirical_family_resample_extrema": [min(samples), max(samples)],
                           "family_resample_draws": len(samples),
                           "right_only": [name for name, signal in signals.items() if signal > 0],
                           "left_only": [name for name, signal in signals.items() if signal < 0]}
        pairs[f"{left} / {right}"] = pair
    return result, pairs


def elapsed_for(raw, task_specs, profiles, counts):
    expected = {(task["id"], profile, block) for task, profile, block in product(task_specs, profiles, (0, 1))}
    assert len(raw["samples"]) == len(expected)
    assert {(row["id"], row["profile"], row["block"]) for row in raw["samples"]} == expected
    tasks = {}
    for task in task_specs:
        groups = [row for row in raw["samples"] if row["id"] == task["id"]]
        for block in (0, 1):
            wanted = profiles if block == 0 else profiles[::-1]
            assert [row["profile"] for row in groups if row["block"] == block] == wanted
        tasks[task["id"]] = {}
        for profile in profiles:
            rows = [row for row in groups if row["profile"] == profile]
            values = [(row["first_ns"] + (row["retry_ns"] or 0)) / 1e6 for row in rows]
            assert all(row["native_forward_ns"] <= value * 1e6 + 1 for row, value in zip(rows, values, strict=True))
            tasks[task["id"]][profile] = [min(values), median(values), max(values)]
    totals = {}
    supported = {task["id"] for task in task_specs if task["target"] is not None}
    for profile in profiles:
        elapsed_ms = sum(value[profile][1] * 2 for key, value in tasks.items() if key in supported)
        successes = counts[profile]["final"] * 2
        totals[profile] = {"supported_seconds": elapsed_ms / 1000, "supported_successes": successes,
                           "seconds_per_success": elapsed_ms / successes / 1000 if successes else None}
    return {"times_ms_min_median_max": tasks, "supported_totals": totals}



def diagnostic(raw, baseline, archive, path, profiles):
    roster = read(path)["roster"]
    clocks = {(row["id"], row["profile"]): row for row in archive["samples"]}
    assert len(clocks) == len(archive["samples"]) == len(roster) * len(profiles)
    assert set(raw["rows"]) == set(roster)
    assert raw["model"] == baseline["model"] and raw["packages"] == baseline["packages"]
    result = {}
    for task in roster:
        result[task] = {}
        for profile in profiles:
            row = raw["rows"][task][profile]
            original = baseline["rows"][task][profile]
            assert row["prompt"] == original["prompt"]
            assert row["options"] + ["UNSUPPORTED"] == original["options"]
            assert row["first"] in row["options"] and row["retry"] is None
            assert row["final_disposition"] == row["first_disposition"]
            assert sum(call["forwards"] for call in row["logits"]) == row["native_positions"]
            elapsed = clocks[task, profile]
            assert elapsed["retry_ns"] is None and elapsed["native_forward_ns"] <= elapsed["first_ns"]
            result[task][profile] = {"disposition": row["first_disposition"],
                                     "selected_tokens": len(row["selected_tokens"]),
                                     "native_positions": row["native_positions"],
                                     "elapsed_ms": elapsed["first_ns"] / 1e6}
    return result


def chart(result, profiles, target):
    import matplotlib
    matplotlib.use("svg")
    import matplotlib.pyplot as plt

    plt.rcParams.update({"svg.hashsalt": "pinned-rt31-profile", "font.size": 10, "svg.fonttype": "none"})
    fig, axes = plt.subplots(1, 2, sharey=True, figsize=(9.2, 4))
    for ax, (seed, run) in zip(axes, result["timing"].items(), strict=True):
        labels = list(run["times_ms_min_median_max"])
        for row, task in enumerate(labels):
            for label, shift, color, marker in zip(profiles, (-.19, 0, .19),
                                                  ("#104c71", "#a75225", "#31734f"), ("o", "s", "^"), strict=True):
                lo, mid, hi = run["times_ms_min_median_max"][task][label]
                ax.errorbar(mid, row + shift, xerr=[[mid - lo], [hi - mid]], fmt=marker, markersize=4,
                            color=color, capsize=2, label=label if row == 0 else None)
        ax.set_yticks(range(len(labels)), labels=labels)
        ax.grid(axis="x", alpha=.22)
        ax.set_title(f"Run {seed}")
        ax.set_xlabel("First + any repair, wall time (ms)")
    axes[1].legend(loc="best", fontsize=8)
    fig.tight_layout()
    fig.savefig(target, metadata={"Date": None})
    target.write_text("\n".join(line.rstrip() for line in target.read_text().splitlines()) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    fixtures = read(args.directory / "tasks.json")
    profiles, task_specs = fixtures["profiles"], fixtures["tasks"]
    primary = read(args.directory / "evidence.json")
    totals, pairs = acceptance(primary, task_specs, profiles)
    result = {"profiles": totals, "pairs": pairs,
              "diagnostic": diagnostic(read(args.directory / "diagnostic.json"), primary,
                                       read(args.directory / "diagnostic-timing.json"),
                                       args.directory / "diagnostic-protocol.json", profiles),
              "timing": {
        seed: elapsed_for(read(args.directory / f"timing-{seed}.json"), task_specs, profiles, totals)
        for seed in (37, 91)
    }}
    if args.chart:
        chart(result, profiles, args.chart)
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
