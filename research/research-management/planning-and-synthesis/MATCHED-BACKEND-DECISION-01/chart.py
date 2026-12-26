"""Draw medians and observed extrema of the paired relative durations."""

import json
import sys
from pathlib import Path

import matplotlib
matplotlib.use("svg")
from matplotlib import pyplot as plt


evidence, output = map(Path, sys.argv[1:])
data = json.loads(evidence.read_bytes())
plt.rcParams.update({"svg.hashsalt": "matched-backend-decision", "font.size": 10, "svg.fonttype": "none"})
fig, axes = plt.subplots(1, 2, figsize=(9.8, 4.35), sharey=True)
profiles = ["GCC Debug", "LLVM Debug", "LLVM Release", "Rust Release", "LLVM ORC", "Cranelift"]
for ax, name, label in zip(axes, ["launch", "warm"], ["Short process · 10 paired trials", "Warm loop · 14 paired batches"]):
    ax.axvline(1, color="#4c5965", linestyle="--", linewidth=1)
    ax.set_yticks(range(len(profiles)), labels=profiles)
    ax.set_ylim(len(profiles) - 0.5, -0.5)
    ax.set_xscale("log")
    ax.grid(axis="x", alpha=0.18)
    ax.set_title(label)
    ax.set_xlabel("Duration relative to matched LLVM Release")
    for pos, profile in enumerate(profiles):
        row = data[name]["pooled"].get(profile)
        if row is None:
            ax.text(0.25, pos, "No matched sample", color="#4b5156", va="center",
                    transform=ax.get_yaxis_transform())
            continue
        median = row["median_ratio"]
        ax.errorbar(median, pos, xerr=[[median - row["min_ratio"]], [row["max_ratio"] - median]],
                    fmt="o", color="#135779", markersize=4.5, capsize=3)
    if name == "launch":
        ticks = [0.7, 1, 2, 4, 8, 16]
        ax.set_xlim(0.58, 22)
    else:
        ticks = [0.9, 1, 1.1, 1.2, 1.3]
        ax.set_xlim(0.88, 1.32)
    ax.set_xticks(ticks, labels=[str(tick) for tick in ticks])
    ax.tick_params(which="minor", labelbottom=False)
fig.suptitle("Matched checked-add backend timings", fontsize=15, fontweight="bold")
fig.text(0.5, 0.06, "Dot: median paired ratio  ·  Bar: observed min–max  ·  Axes have different ranges",
         ha="center", color="#283d4b", fontsize=10)
fig.subplots_adjust(left=0.15, right=0.95, top=0.80, bottom=0.20, wspace=0.15)
fig.savefig(output, metadata={"Date": None})
# Keep the SVG friendly to whitespace checks without changing drawing commands.
output.write_text("\n".join(line.rstrip() for line in output.read_text().splitlines()) + "\n")
