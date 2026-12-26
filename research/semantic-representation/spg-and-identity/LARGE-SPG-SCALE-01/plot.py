"""Render the large-SPG scale charts from the measured samples.

Reads `samples.json` (produced by `draft/build/server/tests/large_spg_scale.py`)
and draws one log-log panel per surface stage: wall-clock stage time against
the fixture function count N. Every plotted value is a measured single-run
wall-clock observation from the recorded run; the figure carries no
interpolated or estimated points. The output is the committed chart the
report references.
"""

from collections import defaultdict
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

HERE = Path(__file__).resolve().parent
samples = json.loads((HERE / "samples.json").read_text())

# One panel per suite; inside a panel, one line per measured stage.
LINES = {
    "library": [
        ("body_index_build", "BodyIndex build"),
        ("body_index_rebuild", "BodyIndex rebuild"),
        ("version_hash", "VersionHash"),
        ("graph_admission", "Graph admission"),
        ("closure_projection", "Closure projection"),
        ("closure_validation", "Closure validation"),
        ("package_save", "Snapshot save"),
        ("package_load", "Snapshot load + identity"),
    ],
    "migration": [
        ("authoring_apply", "Legacy authoring (change set)"),
        ("verification", "Verification (Boogie/Z3)"),
        ("migration", "migrate_unified_copy"),
        ("migrated_load", "Migrated package load + identity"),
    ],
}

suite_samples = defaultdict(list)
for sample in samples["samples"]:
    suite_samples[sample["suite"]].append(sample)
for rows in suite_samples.values():
    rows.sort(key=lambda sample: sample["n"])

figure, axes = plt.subplots(1, len(LINES), figsize=(11, 4.6), sharey=False)
for axis, (suite, stages) in zip(axes, LINES.items()):
    rows = suite_samples[suite]
    for stage, label in stages:
        points = [(sample["n"], sample["stages_ns"][stage] / 1e6) for sample in rows]
        axis.plot([n for n, _ in points], [ms for _, ms in points],
                  marker="o", markersize=3.5, linewidth=1.2, label=label)
    axis.set_xscale("log")
    axis.set_yscale("log")
    axis.set_xlabel("Fixture function count N")
    axis.set_title(f"{suite} suite" if suite == "library" else f"{suite} suite (e2e, Boogie)")
    axis.grid(True, which="both", alpha=0.25)
    axis.set_xticks(sorted({sample["n"] for sample in rows}))
    axis.get_xaxis().set_major_formatter(matplotlib.ticker.ScalarFormatter())
axes[0].set_ylabel("Measured stage time (ms)")
axes[-1].legend(fontsize=7, loc="center left", bbox_to_anchor=(1.02, 0.5))
figure.suptitle(
    "Large-SPG surfaces: measured stage time against fixture scale "
    f"(rev {samples['revision'][:8]}, {samples['machine']['cpu_model']}, seed {samples['parameters']['seed']})",
)
figure.tight_layout(rect=(0, 0, 0.86, 0.94))
output = HERE / "scale.png"
figure.savefig(output, dpi=150)
print(f"wrote {output}")
