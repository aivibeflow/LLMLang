"""Plot paired end-to-end phase timings, with observed batch ranges."""

from collections import defaultdict
from io import StringIO
import json
from pathlib import Path
from statistics import median
import sys

import matplotlib
matplotlib.use("Agg")
from matplotlib import pyplot as plt


def main(ledger, output):
    """Render verification and native build without recomputing measurements."""
    data = json.loads(ledger.read_bytes())
    grouped = defaultdict(list)
    for pair in data["pairs"]:
        grouped[pair["workload"], pair["scenario"]].append(pair["results"])
    keys = [(name, scenario) for name in ("hello", "scalar-2", "scalar-12")
            for scenario in ("cold", "warm", "body", "contract") if (name, scenario) in grouped]
    fig, axes = plt.subplots(1, 2, figsize=(11, 5.0), layout="constrained", sharey=True)
    for axis, phase, title in zip(axes, ("verify", "build"), ("Workspace verification", "Native build"), strict=True):
        for i, route in enumerate(("fresh", "history")):
            samples = [[r[route][phase]["ns"] / 1e6 for r in grouped[key]] for key in keys]
            middle = [median(row) for row in samples]
            errors = [[value - min(row) for value, row in zip(middle, samples, strict=True)],
                      [max(row) - value for value, row in zip(middle, samples, strict=True)]]
            axis.errorbar(middle, [slot + (i - 0.5) * 0.26 for slot in range(len(keys))], xerr=errors,
                          fmt=("o", "s")[i], label=route.title(), capsize=3)
        axis.set_xlabel("Wall time (ms)")
        axis.set_title(title)
        axis.grid(axis="x", alpha=0.25)
    axes[0].set(yticks=range(len(keys)), yticklabels=[f"{name} · {scenario}" for name, scenario in keys])
    axes[0].invert_yaxis()
    axes[1].legend(loc="lower right")
    with matplotlib.rc_context({"svg.hashsalt": "llmlang-native-build-replay-01"}):
        svg = StringIO()
        fig.savefig(svg, format="svg", metadata={"Date": None})
    output.write_text("\n".join(line.rstrip() for line in svg.getvalue().splitlines()) + "\n")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
