"""Render the measured grammar compilation and token-loop distributions."""

import argparse
import json
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def main():
    """Plot independent units on labeled axes using all recorded samples."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("timings", type=Path)
    parser.add_argument("chart", type=Path)
    args = parser.parse_args()
    plt.rcParams["svg.hashsalt"] = "llmlang-xgrammar-scalar-replay-01"
    plt.rcParams["svg.fonttype"] = "none"
    data = json.loads(args.timings.read_text())
    samples = data["samples"]
    tokens = samples["tokens_per_sample_including_stop"]
    fig, (compile_axis, token_axis) = plt.subplots(1, 2, figsize=(9, 3.1), constrained_layout=True)
    compile_axis.boxplot([[value / 1_000_000 for value in samples["compilation_ns"]]], orientation="horizontal")
    compile_axis.set(yticks=[1], yticklabels=["Uncached"], xlabel="Milliseconds per compilation",
                     title="Strict schema compilation")
    paths = ("match", "match_and_mask")
    token_axis.boxplot([[value / (1_000 * tokens) for value in samples["loop_ns"][mode]]
                        for mode in paths], orientation="horizontal")
    token_axis.set(yticks=[1, 2], yticklabels=["Match", "Match + mask"], xlabel="Microseconds per token",
                   title="Incremental token loop")
    fig.suptitle(f"XGrammar scalar reply, {data['repetitions']} repetitions per route")
    fig.savefig(args.chart, metadata={"Date": None})
    svg = args.chart.read_text(encoding="utf-8")
    args.chart.write_text("\n".join(line.rstrip() for line in svg.splitlines()) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
