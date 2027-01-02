"""Plot logical bytes newly stored for seven selected edits at 64 callables."""

from io import StringIO
import json
from pathlib import Path
import sys

import matplotlib
matplotlib.use("Agg")
from matplotlib import pyplot as plt


def main(output):
    """Read measured byte counts from the experiment's receipt."""
    ledger = json.loads(Path(__file__).with_name("evidence.json").read_text())
    selected = {
        "interface": "Interface",
        "contract": "Contract",
        "result-type": "Result type",
        "body": "Body",
        "test-domain": "Test domain",
        "model-profile": "Model profile",
        "checker": "Checker",
    }
    layouts = {"whole": "Whole archive", "by-kind": "By kind", "by-record": "By record"}
    values = {(r["edit"], r["layout"]): r["new_bytes"] for r in ledger["records"] if r["entries"] == 64}
    figure, axes = plt.subplots(figsize=(9.5, 5.2), layout="constrained")
    for index, (layout, label) in enumerate(layouts.items()):
        axes.barh([i + (index - 1) * 0.24 for i in range(len(selected))],
                  [values[edit, layout] / 1024 for edit in selected], height=0.21, label=label,
                  hatch=("", "//", "xx")[index], edgecolor="#27364a")
    axes.set(yticks=range(len(selected)), yticklabels=list(selected.values()),
             xlabel="New logical bytes (KiB)", title="SPG archive edits at 64 callables")
    axes.invert_yaxis()
    axes.grid(axis="x", alpha=0.25)
    axes.legend(loc="upper center", bbox_to_anchor=(0.5, -0.15), ncol=3)
    with matplotlib.rc_context({"svg.hashsalt": "rt05-mixed-artifact"}):
        svg = StringIO()
        figure.savefig(svg, format="svg", metadata={"Date": None})
    output.write_text("\n".join(line.rstrip() for line in svg.getvalue().splitlines()) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
