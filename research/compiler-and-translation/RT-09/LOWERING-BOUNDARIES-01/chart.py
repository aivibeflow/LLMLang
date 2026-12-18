"""Chart the two bounded native lowering paths at separate units."""

import argparse
from collections import defaultdict
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
matplotlib.rcParams.update({"svg.fonttype": "none", "svg.hashsalt": "lowering-boundaries"})
import matplotlib.pyplot as plt


def main():
    """Show stage distributions without mixing microseconds and milliseconds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path)
    parser.add_argument("output", type=Path)
    options = parser.parse_args()
    variants = json.loads(options.ledger.read_text())["variants"]
    stages = [row for variant in variants for row in variant["timings"]]
    native = defaultdict(list)
    for variant in variants:
        for row in variant["native"]:
            native[row["route"], row["optimization"]].append(row["compile_link_ns"] / 1e6)
    fig, (emit, compile_native) = plt.subplots(1, 2, figsize=(9.5, 4.0))
    emit_data = [[row[field] / 1000 for row in stages] for field in ("direct_c_ns", "normalize_ns", "ir_to_c_ns")]
    emit_data.append([(row["normalize_ns"] + row["ir_to_c_ns"]) / 1000 for row in stages])
    emit.boxplot(emit_data, tick_labels=["Direct → C", "Normalize", "IR → C", "IR route total"])
    emit.set_ylabel("Translation wall time, µs")
    modes = [("direct", "-O0"), ("ordered", "-O0"), ("direct", "-O2"), ("ordered", "-O2")]
    compile_native.boxplot([native[key] for key in modes],
                           tick_labels=["Direct\nO0", "IR\nO0", "Direct\nO2", "IR\nO2"])
    compile_native.set_ylabel("GCC compile and link, ms")
    for axis in (emit, compile_native):
        axis.grid(axis="y", alpha=.25)
    fig.tight_layout()
    fig.savefig(options.output, metadata={"Date": None})
    options.output.write_text("\n".join(line.rstrip() for line in options.output.read_text().splitlines()) + "\n")


if __name__ == "__main__":
    main()
