"""Draw lookup costs from the retained repository index timing batches."""

from io import StringIO
import json
from pathlib import Path
from statistics import median
import sys

import matplotlib
matplotlib.use("Agg")
from matplotlib import pyplot as plt


def graph(path, output):
    """Draw measured median time and range, grouped by workload index size."""
    data = json.loads(path.read_text())
    samples = data["results"]
    figure, axes = plt.subplots(figsize=(8.2, 4.5), layout="constrained")
    for i, (key, label, marker) in enumerate((
        ("json_each_lookup", "Reparse JSON", "o"), ("json_preloaded", "Preloaded JSON", "s"),
        ("index_v1", "Fixed-width positional lookup", "^"),
    )):
        rows = [[batch["batch_ns"][key] / (data["batch"] * 1e3) for batch in group["batches"]]
                for group in samples]
        middle = [median(row) for row in rows]
        errors = [[median(row) - min(row) for row in rows], [max(row) - median(row) for row in rows]]
        axes.errorbar([j + (i - 1) * 0.12 for j in range(len(samples))], middle, yerr=errors,
                      fmt=marker, label=label, capsize=4)
    axes.set(yscale="log", xticks=range(len(samples)), xticklabels=[row["count"] for row in samples],
             xlabel="Index entries", ylabel="Time per lookup (µs)", title="Warm synthetic index lookup")
    axes.grid(axis="y", alpha=0.25)
    axes.legend(loc="upper left")
    with matplotlib.rc_context({"svg.hashsalt": "llmlang-repository-range"}):
        svg = StringIO()
        figure.savefig(svg, format="svg", metadata={"Date": None})
    output.write_text("\n".join(line.rstrip() for line in svg.getvalue().splitlines()) + "\n")


if __name__ == "__main__":
    graph(Path(sys.argv[1]), Path(sys.argv[2]))
