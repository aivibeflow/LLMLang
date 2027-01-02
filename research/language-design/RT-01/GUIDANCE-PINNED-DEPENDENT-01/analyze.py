"""Check staged prefix reuse and accepted-edit denominator, and draw paired costs."""
import argparse
import json
from pathlib import Path
from statistics import median


ROUTES = ("whole", "staged")


def read(path):
    return json.loads(path.read_bytes())


def check_routes(receipt):
    counts = {}
    for route in ROUTES:
        rows = [fixture[route] for fixture in receipt["rows"].values()]
        counts[route] = {
            "tasks": len(rows),
            "accepted": sum(row["independent"] == "accepted" for row in rows),
            "inconsistent": sum(row["inconsistent"] for row in rows),
            "get_logits_calls": sum(len(row["logits"]) for row in rows),
            "native_forward_positions": sum(row["forward_positions"] for row in rows),
            "grammar_segments": sum(len(row["segments"]) for row in rows),
            "guidance_round_trips": sum(row["guidance_usage_counts"]["round_trips"] for row in rows),
            "reused_state_at_stage_boundaries": 0,
        }
        for row in rows:
            seen = set()
            previous = []
            for call in row["logits"]:
                prefix = call["cached_positions"]
                tokens = call["token_ids"]
                assert previous[:prefix] == tokens[:prefix] and prefix <= min(len(previous), len(tokens))
                assert call["forwards"] == len(tokens) - prefix
                segment = call["segment"]
                if segment in ("value", "revision") and segment not in seen:
                    assert prefix > 0
                    counts[route]["reused_state_at_stage_boundaries"] += 1
                seen.add(segment)
                previous = tokens
            assert len(row["segments"]) == (1 if route == "whole" else 3)
        for fixture in receipt["rows"].values():
            assert fixture["whole"]["logits"][0]["token_ids"] == fixture["staged"]["logits"][0]["token_ids"]
    return counts


def timing(raw, totals, labels):
    assert len(raw["samples"]) == len(labels) * len(ROUTES) * 3
    results = {}
    for label in labels:
        subset = [row for row in raw["samples"] if row["case"] == label]
        pairs = []
        for block in range(3):
            sequence = [row for row in subset if row["block"] == block]
            assert [row["route"] for row in sequence] == list(ROUTES if block % 2 == 0 else ROUTES[::-1])
            pairs.append({row["route"]: row for row in sequence})
        paired = [row["staged"]["whole_decode_ns"] / row["whole"]["whole_decode_ns"] for row in pairs]
        results[label] = {"paired_staged_to_whole": [min(paired), median(paired), max(paired)]}
        for arm in ROUTES:
            mode = [row[arm] for row in pairs]
            assert all(0 < row["native_forward_ns"] <= row["whole_decode_ns"] for row in mode)
            results[label][arm] = {}
            for boundary in ("whole_decode_ns", "native_forward_ns"):
                values = [row[boundary] / 1e6 for row in mode]
                results[label][arm][boundary.replace("_ns", "_ms")] = [min(values), median(values), max(values)]
    return {
        "setup_ms": raw["common_setup_ns"] / 1e6, "cases": results,
        "totals": {arm: {
            "unique_accepted_edits": totals[arm]["accepted"],
            "measured_seconds": sum(row["whole_decode_ns"] for row in raw["samples"] if row["route"] == arm) / 1e9,
            "seconds_per_accepted_edit": (sum(row["whole_decode_ns"] for row in raw["samples"] if row["route"] == arm)
                / (totals[arm]["accepted"] * 3 * 1e9)) if totals[arm]["accepted"] else None,
        } for arm in ROUTES},
    }


def chart(runs, output):
    import matplotlib
    matplotlib.use("svg")
    import matplotlib.pyplot as plt

    plt.rcParams.update({"svg.hashsalt": "guidance-pinned-dependent", "svg.fonttype": "none", "font.size": 10})
    fig, axes = plt.subplots(1, 2, sharey=True, figsize=(9.2, 3.6))
    for ax, (seed, run) in zip(axes, runs.items(), strict=True):
        labels = list(run["cases"])
        for row, label in enumerate(labels):
            for arm, delta, marker, color in (("whole", -.10, "o", "#3f6d8f"), ("staged", .10, "s", "#b05c1e")):
                minimum, middle, maximum = run["cases"][label][arm]["whole_decode_ms"]
                ax.errorbar(middle, row + delta, xerr=[[middle - minimum], [maximum - middle]],
                            fmt=marker, color=color, capsize=3, label=arm if row == 0 else None)
        ax.set_yticks(range(len(labels)), labels=labels)
        ax.set_title(f"Run {seed}")
        ax.set_xlabel("Wall time for a complete local call (ms)")
        ax.grid(axis="x", alpha=0.20)
    axes[1].legend()
    fig.suptitle("Guidance with pinned TinyStories logits")
    fig.tight_layout()
    fig.savefig(output, metadata={"Date": None})
    output.write_text("\n".join(line.rstrip() for line in output.read_text().splitlines()) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    receipt = read(args.directory / "evidence.json")
    totals = check_routes(receipt)
    runs = {seed: timing(read(args.directory / f"timing-{seed}.json"), totals, receipt["rows"]) for seed in (37, 91)}
    if args.chart:
        chart(runs, args.chart)
    print(json.dumps({"outputs": totals, "timing": runs}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
