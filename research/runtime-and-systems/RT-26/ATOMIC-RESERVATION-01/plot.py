"""Render the archived timing samples and their spread as two SVG charts."""

import argparse
import json
from pathlib import Path
from statistics import median

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt

HERE = Path(__file__).resolve().parent
STYLES = {"mutex": ("Mutex", "o", "#1f4e79"), "packed": ("Packed CAS", "s", "#a63d15")}


def attempts_per_second(row):
    return row["attempts"] * 1_000 / row["elapsed_ns"]


def grants_per_second(row):
    return row["granted"] * 1_000 / row["elapsed_ns"]


def denial_percent(row):
    return 100 * (row["attempts"] - row["granted"]) / row["attempts"]


def retries_per_thousand(row):
    return 1_000 * row["cas_failures"] / row["attempts"]


def render(samples, directory, filename, title, metrics):
    fig, axes = plt.subplots(1, 2, figsize=(9.8, 4.1), layout="constrained")
    fig.suptitle(title, fontweight="bold")
    workers = sorted({row["workers"] for row in samples})
    for axis, (label, metric) in zip(axes, metrics):
        for mode, (name, marker, color) in STYLES.items():
            groups = [[metric(row) for row in samples
                       if row["mode"] == mode and row["workers"] == count]
                      for count in workers]
            if not any(groups) or (mode == "mutex" and metric is retries_per_thousand):
                continue
            centers = [median(group) for group in groups]
            spreads = [[center - min(group) for center, group in zip(centers, groups)],
                       [max(group) - center for center, group in zip(centers, groups)]]
            offset = -0.055 if mode == "mutex" else 0.055
            axis.errorbar([i + offset for i in range(len(workers))], centers,
                          yerr=spreads, capsize=4, marker=marker, color=color,
                          linestyle="--" if mode == "mutex" else "-", label=name)
        axis.set_xticks(range(len(workers)), workers)
        axis.set_xlabel("Concurrent workers")
        axis.set_ylabel(label)
        axis.set_ylim(bottom=0)
        axis.grid(axis="y", alpha=0.25)
        if axis.get_legend_handles_labels()[0]:
            axis.legend(frameon=False)
    fig.savefig(directory / filename, metadata={"Date": None})
    plt.close(fig)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, default=HERE / "observations.json")
    parser.add_argument("--output-dir", type=Path, default=HERE)
    args = parser.parse_args()
    data = json.loads(args.input.read_text())
    repeats = data["parameters"]["repetitions"]
    matplotlib.rcParams.update({"svg.hashsalt": "rt26-atomic", "svg.fonttype": "none"})
    args.output_dir.mkdir(parents=True, exist_ok=True)
    suffix = f" (median and full range, n={repeats})"
    render(data["samples"], args.output_dir, "throughput.svg", "Reservation throughput" + suffix,
           [("Million attempts / s", attempts_per_second),
            ("Million grants with refund / s", grants_per_second)])
    render(data["samples"], args.output_dir, "contention.svg", "Reservation contention" + suffix,
           [("Denied attempts (%)", denial_percent),
            ("CAS failures / 1,000 attempts", retries_per_thousand)])


if __name__ == "__main__":
    main()
