#!/usr/bin/env python3
"""Plot each randomized process pair and its cell median."""

import argparse
import json
from pathlib import Path

import matplotlib.pyplot as plt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    data = json.loads(args.ledger.read_text())
    fig, ax = plt.subplots(figsize=(6.8, 4.3), layout="constrained")
    for block in range(data["trials"]):
        pair = sorted((r for r in data["samples"] if r["block"] == block),
                      key=lambda row: row["producers"])
        ax.plot([0, 1], [row["count"] * 1000 / row["elapsed_ns"] for row in pair],
                "o-", color="#678491", alpha=0.48, label="Same trial block" if block == 0 else None)
    medians = [data["summary"][str(n)]["median_million_per_second"] for n in (1, 4)]
    ax.scatter([0, 1], medians, marker="D", color="#983d1c", label="Cell median", zorder=3)
    ax.set(title="RT-25 · macOS system allocator", ylabel="Million completed packets per second",
           xlim=(-0.25, 1.25), xticks=[0, 1], xticklabels=["1 producer", "4 producers"])
    ax.grid(axis="y", alpha=0.24)
    ax.legend(frameon=False)
    fig.savefig(args.output, dpi=150)
    plt.close(fig)


if __name__ == "__main__":
    main()
