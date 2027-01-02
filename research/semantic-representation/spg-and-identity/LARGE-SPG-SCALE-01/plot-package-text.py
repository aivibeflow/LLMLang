"""Plot the repeated binary snapshot measurements in package-text-samples.json."""

from collections import defaultdict
import json
from pathlib import Path
from statistics import median

import matplotlib.pyplot as plt


def main():
    directory = Path(__file__).resolve().parent
    data = json.loads((directory / "package-text-samples.json").read_text())
    figure, axes = plt.subplots(1, 2, figsize=(9, 4), sharey=True, layout="constrained")
    for axis, stage, title in zip(axes, ("package_save", "package_load"), ("Save", "Load")):
        for variant, label, marker in (
            ("baseline", "Eager text projection", "o"),
            ("candidate", "On-demand text projection", "s"),
        ):
            durations_by_size = defaultdict(list)
            for run in data["runs"][variant]:
                for row in run["samples"]:
                    durations_by_size[row["n"]].append(row["stages_ns"][stage] / 1_000_000)
            sizes = sorted(durations_by_size)
            series = [durations_by_size[size] for size in sizes]
            (line,) = axis.plot(sizes, [median(values) for values in series], marker=marker, label=label)
            axis.fill_between(
                sizes, [min(values) for values in series], [max(values) for values in series],
                alpha=0.16, color=line.get_color(),
            )
        axis.set(xscale="log", yscale="log", title=title, xlabel="Functions", xticks=sizes)
        axis.set_xticklabels([f"{size:,}" for size in sizes])
        axis.grid(axis="y", alpha=0.25)
    axes[0].set_ylabel("Wall time (ms)")
    axes[0].legend(loc="upper left")
    figure.suptitle("Binary SPG snapshots · median and range of three runs")
    figure.savefig(directory / "package-text-scale.png", dpi=160)


if __name__ == "__main__":
    main()
