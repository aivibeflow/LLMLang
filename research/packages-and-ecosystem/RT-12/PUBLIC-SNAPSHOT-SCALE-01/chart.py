"""Plot package archive size and observed assembly latency at each fixture scale."""

import argparse
import json
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def main():
    """Render all paired configurations and per-setting observed ranges."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    data = json.loads(args.input.read_text())
    trials = data["trials"]
    counts = sorted({row["count"] for row in trials})
    fig, (latency, size) = plt.subplots(1, 2, figsize=(9.6, 3.6), constrained_layout=True)
    plt.rcParams.update({"svg.hashsalt": "llmlang-public-snapshot-scale-01", "svg.fonttype": "none"})
    for provider, marker in (("memory", "o"), ("sqlite", "s")):
        for budget, style in ((32, "--"), (4096, "-")):
            point, lower, upper = [], [], []
            for count in counts:
                median = data["medians"][f"{count}/{provider}/{budget}"]["assemble_ns"] / 1_000_000
                values = [row["assemble_ns"] / 1_000_000 for row in trials if row["count"] == count
                          and row["provider"] == provider and row["index_record_budget"] == budget]
                point.append(median)
                lower.append(median - min(values))
                upper.append(max(values) - median)
            latency.errorbar(counts, point, yerr=(lower, upper), marker=marker, linestyle=style,
                             label=f"{provider}, {budget} records", capsize=3)
    for field, label, marker in (("stored_bytes", "Stored", "o"), ("deflate_bytes", "DEFLATE", "s")):
        size.plot(counts, [next(row[field] for row in trials if row["count"] == count) / 1024 for count in counts],
                  label=label, marker=marker)
    for axis in (latency, size):
        axis.set_xscale("log", base=2)
        axis.set_yscale("log")
        axis.set(xticks=counts, xticklabels=counts, xlabel="Objects in exact closure")
        axis.legend(frameon=False, fontsize="small")
    latency.set(ylabel="Milliseconds (log scale)", title="Assembly wall time")
    size.set(ylabel="Archive KiB (log scale)", title="Exact physical size")
    fig.savefig(args.output, metadata={"Date": None})
    svg = args.output.read_text(encoding="utf-8")
    args.output.write_text("\n".join(line.rstrip() for line in svg.splitlines()) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
