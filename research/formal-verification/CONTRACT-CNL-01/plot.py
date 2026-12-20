"""Draw median round-trip times and the observed batch range."""

from io import StringIO
import json
from pathlib import Path
import sys

import matplotlib
matplotlib.use("Agg")
from matplotlib import pyplot as plt


def main(output):
    """Render the recorded batch measurements without rerunning the experiment."""
    data = json.loads(Path(__file__).with_name("timing.json").read_text())["summary"]
    figure, axes = plt.subplots(figsize=(8.4, 4.2), layout="constrained")
    families = ("lookup", "cleanup", "progress")
    modes = ("sentences", "hybrid")
    for index, (mode, marker) in enumerate(zip(modes, ("o", "s"), strict=True)):
        rows = [data[f"{family}/{mode}"] for family in families]
        median = [row["median_us"] for row in rows]
        low = [row["median_us"] - row["min_us"] for row in rows]
        high = [row["max_us"] - row["median_us"] for row in rows]
        axes.errorbar(median, [i + (index - 0.5) * 0.24 for i in range(len(rows))],
                      xerr=[low, high], fmt=marker, capsize=4, label=mode.title())
    axes.set(yticks=range(len(families)), yticklabels=[family.title() for family in families],
             xlabel="Time per round trip (µs)", title="Controlled contract presentation round trips")
    axes.invert_yaxis()
    axes.set_xlim(left=0)
    axes.grid(axis="x", alpha=0.25)
    axes.legend(loc="upper right")
    with matplotlib.rc_context({"svg.hashsalt": "contract-cnl-01"}):
        svg = StringIO()
        figure.savefig(svg, format="svg", metadata={"Date": None})
    output.write_text("\n".join(line.rstrip() for line in svg.getvalue().splitlines()) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
