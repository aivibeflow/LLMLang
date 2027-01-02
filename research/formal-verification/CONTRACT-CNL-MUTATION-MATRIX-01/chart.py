"""Chart measured automated review cost for the three bounded families."""

from argparse import ArgumentParser
import json
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def main():
    """Plot median cost by method and presentation, with units on both views."""
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    data = json.loads(args.input.read_text())
    plt.rcParams.update({"svg.hashsalt": "llmlang-cnl-mutation-matrix-01", "svg.fonttype": "none"})
    fig, axes = plt.subplots(1, 2, figsize=(9.4, 3.5), sharey=True, constrained_layout=True)
    groups = tuple(data["median_ns"])
    gates = (("round_trip", "Round trip"), ("scenarios", "Scenarios"), ("exact_packet", "Exact packet"))
    for axis, presentation in zip(axes, ("sentence", "hybrid"), strict=True):
        for index, (method, label) in enumerate(gates):
            axis.bar([position + (index - 1) * 0.24 for position in range(len(groups))],
                     [data["median_ns"][family][presentation][method] / 1000 for family in groups],
                     width=0.22, label=label)
        axis.set(xticks=range(len(groups)), xticklabels=groups, title=presentation.capitalize())
    axes[0].set_ylabel("Median µs per check")
    axes[1].legend(frameon=False, fontsize="small")
    fig.suptitle("Automated review checks by bounded requirement family")
    fig.savefig(args.output, metadata={"Date": None})
    svg = args.output.read_text(encoding="utf-8")
    args.output.write_text("\n".join(line.rstrip() for line in svg.splitlines()) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
