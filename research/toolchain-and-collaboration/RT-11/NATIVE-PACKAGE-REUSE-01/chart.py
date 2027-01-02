"""Plot the paired native build and exact local reuse observations."""

import argparse
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
from matplotlib import pyplot as plt

CASES = (("unchanged", "Same exact snapshot"), ("greeting", "Greeting body edit"),
         ("unused-dependency-member", "Unused provider member"))


def plot(receipt, path):
    """Render paired raw cases with logarithmic milliseconds and clear route labels."""
    plt.rcParams.update({"svg.hashsalt": "llmlang-native-package-reuse-01", "svg.fonttype": "none",
                         "font.family": "DejaVu Sans", "font.size": 10})
    fig, axes = plt.subplots(ncols=3, figsize=(11, 3.8), layout="constrained")
    for axis, (case, title) in zip(axes, CASES, strict=True):
        pairs = [record["result"]["rows"] for record in receipt["pairs"] if record["case"] == case]
        for pair in pairs:
            values = [pair[route]["route_ns"] / 1e6 for route in ("full", "incremental")]
            axis.plot((0, 1), values, marker="o", lw=0.9, alpha=0.42, color="#22656b")
        axis.set(title=f"{title}\n{len(pairs)} pairs", yscale="log", ylabel="Route elapsed (ms)")
        axis.set_xticks((0, 1), ("Full build", "Local cache"))
        axis.grid(axis="y", alpha=0.25)
    fig.suptitle("Native Toolchain compilation and exact package-level reuse", weight="bold")
    fig.savefig(path, metadata={"Date": None})
    plt.close(fig)
    path.write_text("\n".join(line.rstrip() for line in path.read_text().splitlines()) + "\n")


def main():
    """Read the retained raw timing ledger and write a repeatable SVG."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    plot(json.loads(args.input.read_text()), args.output)


if __name__ == "__main__":
    main()
