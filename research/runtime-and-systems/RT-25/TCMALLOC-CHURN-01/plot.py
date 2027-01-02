"""Render the throughput and memory comparisons from RT-25 observations."""

import argparse
import json
from pathlib import Path
from statistics import median

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

LABELS = {
    "glibc": ("glibc", "o", "#315b7d", "-"),
    "jemalloc": ("jemalloc", "^", "#51612c", "--"),
    "gperftools": ("gperftools TCMalloc", "s", "#a14b1d", "-."),
    "google": ("Google TCMalloc", "D", "#694394", ":"),
}


def throughput(row):
    return row["ops"] * 1_000 / row["elapsed_ns"]


def plot(data, output, rows, title, ylabel):
    fig, axes = plt.subplots(2, 2, figsize=(10.6, 6.8), sharey="row", layout="constrained")
    fig.get_layout_engine().set(rect=(0, 0, 1, 0.90))
    fig.suptitle(title, y=0.99, fontweight="bold")
    fig.supxlabel("Worker threads (on two pinned CPUs)")
    for (label, profile, metric), row_axes in zip(rows, axes):
        for ownership, axis in zip(("local", "handoff"), row_axes):
            workers = sorted({row["workers"] for row in data
                              if row["profile"] == profile and row["ownership"] == ownership})
            for provider_index, (provider, style) in enumerate(LABELS.items()):
                name, marker, color, line = style
                samples = [[metric(row) for row in data
                            if (row["workers"], row["provider"], row["profile"], row["ownership"])
                            == (n, provider, profile, ownership)] for n in workers]
                centers = [median(values) for values in samples]
                spreads = [[m - min(v) for m, v in zip(centers, samples)],
                           [max(v) - m for m, v in zip(centers, samples)]]
                positions = [n + 0.07 * (provider_index - 1.5) for n in range(len(workers))]
                axis.errorbar(positions, centers, yerr=spreads, capsize=3, color=color,
                              linestyle=line, marker=marker, markersize=5, label=name)
            axis.set_xticks(range(len(workers)), workers)
            axis.set_xlim(-0.25, len(workers) - 0.75)
            axis.set_ylim(bottom=0)
            axis.grid(axis="y", alpha=0.25)
            axis.set_title(f"{label}, {'same-thread free' if ownership == 'local' else 'handoff'}")
            if ownership == "local":
                axis.set_ylabel(ylabel)
    handles, names = axes[0, 0].get_legend_handles_labels()
    fig.legend(handles, names, loc="upper center", bbox_to_anchor=(0.5, 0.955),
               ncols=4, frameon=False)

    fig.savefig(output, metadata={"Date": None})
    plt.close(fig)
    # Keep Matplotlib's SVG path commands while removing end-of-line whitespace.
    output.write_text("".join(f"{line.rstrip()}\n" for line in output.read_text().splitlines()))


def main():
    here = Path(__file__).resolve().parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, default=here / "observations.json")
    parser.add_argument("--output-dir", type=Path, default=here)
    args = parser.parse_args()
    evidence = json.loads(args.input.read_text())
    suffix = f" (median and observed range, n={evidence['parameters']['trials']})"
    matplotlib.rcParams.update({"svg.hashsalt": "rt25-tcmalloc-churn", "svg.fonttype": "none"})
    args.output_dir.mkdir(parents=True, exist_ok=True)
    plot(evidence["samples"], args.output_dir / "throughput.svg",
         [("16–512 B", "small", throughput), ("64 B–16 KiB", "mixed", throughput)],
         "Allocation and release throughput" + suffix, "Million cycles / s")
    plot(evidence["samples"], args.output_dir / "memory.svg",
         [("Process peak", "mixed", lambda row: row["peak_rss_kib"] / 1024),
          ("50 ms after free", "mixed", lambda row: row["post_free_rss_kib"] / 1024)],
         "Resident memory for 64 B–16 KiB allocations" + suffix, "Process RSS (MiB)")


if __name__ == "__main__":
    main()
