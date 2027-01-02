"""Plot recorded native builds and checked ABI-call distributions."""

import argparse
import json
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def main():
    """Render measured distributions on separately labeled logarithmic axes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("observations", type=Path)
    parser.add_argument("chart", type=Path)
    options = parser.parse_args()
    data = json.loads(options.observations.read_text())
    names = ("llmlang", "c++", "rust", "go")
    deployments = [[row for row in data["samples"] if row["profile"] == name] for name in names]
    metrics = (
        ("Native build", "Milliseconds per shared object (log scale)",
         [[row["build_ns"] / 1_000_000 for row in rows] for rows in deployments]),
        ("ABI harness plus oracle", "Nanoseconds per checked call (log scale)",
         [[row["native"]["elapsed_ns"] / data["calls_per_sample"] for row in rows] for rows in deployments]),
    )
    plt.rcParams.update({"svg.hashsalt": "llmlang-matched-scalar-builds-01", "svg.fonttype": "none"})
    fig, axes = plt.subplots(1, 2, figsize=(9.5, 3.2), constrained_layout=True)
    for axis, (title, units, samples) in zip(axes, metrics, strict=True):
        axis.boxplot(samples, orientation="horizontal")
        axis.set(yticks=[1, 2, 3, 4], yticklabels=["LLMLang", "C++", "Rust", "Go"], xlabel=units, title=title)
        axis.set_xscale("log")
    count = len(deployments[0])
    fig.suptitle(f"T04 two-version fixture, {count} samples per build route")
    fig.savefig(options.chart, metadata={"Date": None})
    svg = options.chart.read_text(encoding="utf-8")
    options.chart.write_text("\n".join(line.rstrip() for line in svg.splitlines()) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
