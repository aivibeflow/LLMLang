"""Plot paired process CPU and traced peak ratios with their observed ranges."""

import argparse
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt


def main():
    """Render a standalone chart from the exact machine-readable analysis."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("output", type=Path)
    options = parser.parse_args()
    data = json.loads(options.evidence.read_text())
    plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 9, "svg.hashsalt": "fixed-order-parsed-cost"})
    fig, axes = plt.subplots(2, 2, figsize=(10, 5.7), sharey=True)
    rows = [(route, seed) for route in ("C1", "C2", "C4") for seed in ("37", "91")]
    labels = [f"{route} · seed {seed}" for route, seed in rows]
    metrics = (("paired_cpu_ratio", "Process CPU / C2"), ("paired_peak_ratio", "Traced peak / C2"))
    scales = {}
    for metric, _ in metrics:
        ranges = [route[metric] for replay in data["replays"].values() for boundary in replay.values()
                  for route in boundary["routes"].values()]
        bottom = min(1 / 1.03, *(value["min"] for value in ranges))
        top = max(1.03, *(value["max"] for value in ranges))
        padding = (top - bottom) * 0.05
        scales[metric] = (bottom - padding, top + padding)
    for axis_row, (boundary, boundary_title) in zip(axes, (
        ("interpret", "Interpreter"), ("encode_publication", "Interpreter + canonical packet"),
    ), strict=True):
        for axis, (metric, metric_title) in zip(axis_row, metrics, strict=True):
            axis.axvspan(1 / 1.03, 1.03, color="#e5eff4", zorder=0)
            axis.axvline(1, color="#52585b", linewidth=1, linestyle="--")
            for pos, (route, seed) in enumerate(rows):
                values = data["replays"][seed][boundary]["routes"][route][metric]
                point = values["median"]
                errors = [[point - values["min"]], [values["max"] - point]]
                axis.errorbar(point, pos, xerr=errors, fmt="o" if seed == "37" else "s",
                              color="#214f6d" if seed == "37" else "#9c422b",
                              markersize=4, capsize=2, linewidth=1)
            axis.set_xlim(*scales[metric])
            axis.set_yticks(range(len(rows)), labels=labels)
            axis.set_title(f"{boundary_title}\n{metric_title}", loc="left", fontweight="semibold")
            axis.grid(axis="x", color="#edf0f2")
            axis.spines[["top", "right"]].set_visible(False)
    axes[0][0].set_ylim(len(rows) - 0.5, -0.5)
    fig.suptitle("Fixed-order routes on the same 768 typed cases", fontsize=14, fontweight="semibold")
    fig.text(0.5, 0.02, "Median and observed range of paired full-sweep ratios. Shading marks the 3% tie band.",
             ha="center")
    fig.tight_layout(rect=(0, 0.06, 1, 0.93))
    fig.savefig(options.output, format=options.output.suffix.removeprefix("."), metadata={"Date": None})
    plt.close(fig)
    if options.output.suffix == ".svg":
        lines = options.output.read_text().splitlines()
        options.output.write_text("\n".join(line.rstrip() for line in lines) + "\n")


if __name__ == "__main__":
    main()
