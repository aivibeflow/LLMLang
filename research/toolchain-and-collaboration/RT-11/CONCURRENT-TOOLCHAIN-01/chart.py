"""Render batch throughput and request latency from the complete observation ledger."""

import argparse
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
matplotlib.rcParams.update({"svg.fonttype": "none", "svg.hashsalt": "concurrent-toolchain"})
import matplotlib.pyplot as plt


def main():
    """Show each observed batch rate and the pooled latency range for every cell."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path)
    parser.add_argument("output", type=Path)
    options = parser.parse_args()
    data = json.loads(options.ledger.read_text())
    sizes = sorted({row["functions"] for row in data["records"]})
    batch_size = data["parameters"]["workspaces"]
    fig, axes = plt.subplots(2, len(sizes), figsize=(11.2, 6.3), sharex=True, sharey="row")
    styles = (("cold", "Cold", "#254965", "o", -.11), ("primed", "Primed", "#A14526", "s", .11))
    for column, size in enumerate(sizes):
        rates, latency = axes[:, column]
        rates.set_title(f"{size} functions / workspace")
        for cache, label, color, marker, shift in styles:
            summaries = [row for row in data["summary"] if row["functions"] == size and row["cache"] == cache]
            for row in summaries:
                clients = row["clients"]
                x = clients + shift
                batches = [batch_size * 1e9 / r["elapsed_ns"] for r in data["records"]
                           if r["functions"] == size and r["cache"] == cache and r["clients"] == clients]
                rates.plot([x] * len(batches), batches, linestyle="none", marker=marker, color=color, alpha=.38)
            x = [row["clients"] + shift for row in summaries]
            rates.plot(x, [row["requests_per_second_median"] for row in summaries], color=color,
                       marker=marker, label=label)
            low, middle, high = zip(*(row["latency_ms_p10_p50_p90"] for row in summaries))
            latency.errorbar(x, middle, yerr=[[m - lo for m, lo in zip(middle, low)],
                                             [hi - m for hi, m in zip(high, middle)]],
                             color=color, marker=marker, capsize=4)
        for axis in (rates, latency):
            axis.set_yscale("log")
            axis.set_xticks([1, 2, 4])
            axis.grid(axis="y", alpha=.25)
        latency.set_xlabel("Independent MCP clients")
    axes[0, 0].set_ylabel("Requests / second (log)")
    axes[1, 0].set_ylabel("Per-request latency, ms (log)")
    handles, labels = axes[0, 0].get_legend_handles_labels()
    fig.legend(handles, labels, loc="upper center", ncol=2, frameon=False)
    fig.tight_layout(rect=(0, 0, 1, .93))
    fig.savefig(options.output, metadata={"Date": None})
    options.output.write_text("\n".join(line.rstrip() for line in options.output.read_text().splitlines()) + "\n")


if __name__ == "__main__":
    main()
