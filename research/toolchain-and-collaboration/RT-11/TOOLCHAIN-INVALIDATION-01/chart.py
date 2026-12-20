"""Render paired verification durations without aggregating distinct edits."""

import argparse
import json
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def main():
    """Show every fresh and primed verification from each paired run."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    data = json.loads(args.input.read_text())
    plt.rcParams.update({"svg.hashsalt": "llmlang-toolchain-invalidation-01", "svg.fonttype": "none"})
    fig, axes = plt.subplots(1, 4, figsize=(11, 3.6), sharey=True, constrained_layout=True)
    for edit, axis in zip(data["summary"], axes, strict=True):
        for row in data["records"]:
            if row["edit"] == edit:
                values = [row["arms"][arm]["verification_ns"] / 1_000_000 for arm in ("fresh", "baseline-primed")]
                axis.plot((0, 1), values, color="#355d87", alpha=0.60, marker="o", markersize=3)
        axis.set(xticks=[0, 1], xticklabels=["Fresh", "Primed"], title=edit.replace("-rebinding", " rebind"))
    axes[0].set_ylabel("Verification (ms)")
    fig.suptitle("Exact Toolchain verification across seven pairs per edit")
    fig.savefig(args.output, metadata={"Date": None})
    svg = args.output.read_text(encoding="utf-8")
    args.output.write_text("\n".join(line.rstrip() for line in svg.splitlines()) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
