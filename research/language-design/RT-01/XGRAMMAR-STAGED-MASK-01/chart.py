"""Recompute the isolated timing summaries and render a scoped SVG."""

import argparse
import json
from pathlib import Path
from statistics import median

import matplotlib
matplotlib.use("svg")
import matplotlib.pyplot as plt


def summary(raw):
    cohorts = {}
    assert len(raw["samples"]) == 14
    for mode in ("compact", "whitespace"):
        rows = [row for row in raw["samples"] if row["mode"] == mode]
        assert {row["batch"] for row in rows} == set(range(7))
        assert all(a["order"] == b["order"][::-1] for a, b in zip(rows, rows[1:]))
        assert all(row["tokens_including_eos"] == 310 for row in rows)
        matches = [row["elapsed_ns"]["match"] / 310_000 for row in rows]
        masks = [row["elapsed_ns"]["match_and_mask"] / 310_000 for row in rows]
        ratios = [mask / match for mask, match in zip(masks, matches, strict=True)]
        cohorts[mode] = {
            "compile_ms": [row["compile_ns"] / 1_000_000 for row in rows],
            "match_us_per_token": [min(matches), median(matches), max(matches)],
            "match_and_mask_us_per_token": [min(masks), median(masks), max(masks)],
            "paired_ratio": [min(ratios), median(ratios), max(ratios)],
        }
    return cohorts


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("seed37", type=Path)
parser.add_argument("seed91", type=Path)
parser.add_argument("--svg", type=Path)
args = parser.parse_args()
data = {seed: summary(json.loads(path.read_bytes())) for seed, path in [("37", args.seed37), ("91", args.seed91)]}
if args.svg:
    plt.rcParams.update({"svg.hashsalt": "xgrammar-staged-mask-01", "svg.fonttype": "none", "font.size": 10})
    fig, ax = plt.subplots(figsize=(7.9, 3.7))
    tags = []
    for index, (seed, values) in enumerate(data.items()):
        for shift, (mode, timing) in enumerate(values.items()):
            pos = index * 2 + shift
            tags.append(f"{mode}, run {seed}")
            for key, color, marker, delta, label in (
                ("match_us_per_token", "#206268", "o", 0.10, "Matcher"),
                ("match_and_mask_us_per_token", "#96541c", "s", -0.10, "Matcher and mask"),
            ):
                low, middle, high = timing[key]
                ax.errorbar(middle, pos + delta, xerr=[[middle - low], [high - middle]], fmt=marker,
                            color=color, capsize=3, label=label if pos == 0 else None)
    ax.set_yticks(range(len(tags)), labels=tags)
    ax.set_xscale("log")
    ax.grid(axis="x", alpha=0.2)
    ax.legend(loc="best")
    ax.set_title("XGrammar staged edit replay")
    ax.set_xlabel("Wall time per offered token step (μs, logarithmic scale)")
    fig.tight_layout()
    fig.savefig(args.svg, metadata={"Date": None})
    args.svg.write_text("\n".join(line.rstrip() for line in args.svg.read_text().splitlines()) + "\n")
print(json.dumps(data, indent=2, sort_keys=True))
