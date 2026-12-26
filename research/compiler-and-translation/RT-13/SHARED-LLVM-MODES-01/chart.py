"""Plot timing distributions for a shared LLVM pipeline and alternative host JITs."""

from argparse import ArgumentParser
from collections import defaultdict
import csv
import json
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt


def main():
    """Use raw process samples and keep their different workloads visible."""
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    parser.add_argument("alternative_samples", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    data = json.loads(args.input.read_text())
    with args.alternative_samples.open() as stream:
        alternatives = defaultdict(list)
        for row in csv.DictReader(stream):
            alternatives[row["profile"]].append(int(row["process_ns"]) / 1_000_000)
    plt.rcParams.update({"svg.hashsalt": "llmlang-shared-llvm-modes-01", "svg.fonttype": "none"})
    fig, (shared, jit) = plt.subplots(1, 2, figsize=(10, 4.1), constrained_layout=True)
    ordered = [("aot", 0), ("aot", 3), ("orc", 0), ("orc", 3)]
    shared.boxplot([[row["process_ns"] / 1_000_000 for row in data["measurements"]
                     if row["workload"] == "checked_sadd" and (row["mode"], row["level"]) == pair]
                    for pair in ordered], orientation="horizontal")
    shared.set(yticks=[1, 2, 3, 4], yticklabels=["AOT O0", "AOT O3", "ORC O0", "ORC O3"],
               title="Shared LLVM IR, 9,872 checked calls")
    alternative_order = ["llvm-O0", "llvm-O3", "cranelift-none", "cranelift-speed"]
    jit.boxplot([alternatives[profile] for profile in alternative_order], orientation="horizontal")
    jit.set(yticks=[1, 2, 3, 4], yticklabels=["LLVM O0", "LLVM O3", "Cranelift none", "Cranelift speed"],
            title="Alternative host JIT driver, four calls")
    for axis in (shared, jit):
        axis.set_xscale("log")
        axis.set_xlabel("Process through exit (ms, log scale)")
    fig.savefig(args.output, metadata={"Date": None})
    svg = args.output.read_text(encoding="utf-8")
    args.output.write_text("\n".join(line.rstrip() for line in svg.splitlines()) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
