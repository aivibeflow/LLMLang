"""Plot paired native Toolchain stage times after actual shipped package edits."""

import argparse
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
matplotlib.rcParams.update({"svg.fonttype": "none", "svg.hashsalt": "shipped-edits"})
import matplotlib.pyplot as plt


def main():
    """Draw a line for every cold and primed pair in each route."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path)
    parser.add_argument("output", type=Path)
    options = parser.parse_args()
    data = json.loads(options.ledger.read_text())
    cases = [("greeting", "Greeting body edit"), ("unused-dependency-member", "Unused dependency member")]
    fig, axes = plt.subplots(2, 3, figsize=(9.2, 5.9), sharey=True)
    for row, (case, label) in enumerate(cases):
        for col, (stage, title) in enumerate((("verify", "Verify"), ("commit", "Commit"), ("native", "Native build"))):
            axis = axes[row, col]
            for pair in data["pairs"]:
                if pair["case"] == case:
                    values = [pair["cells"][arm][stage]["ns"] / 1e6 for arm in ("fresh", "primed")]
                    axis.plot((0, 1), values, color="#254965", marker="o", alpha=.6)
            axis.set_xticks((0, 1), ("Fresh", "Primed"))
            axis.grid(axis="y", alpha=.25)
            if row == 0:
                axis.set_title(title)
            if col == 0:
                axis.set_ylabel(f"{label}\nWall time, ms")
    fig.tight_layout()
    fig.savefig(options.output, metadata={"Date": None})
    options.output.write_text("\n".join(line.rstrip() for line in options.output.read_text().splitlines()) + "\n")


if __name__ == "__main__":
    main()
