"""Verify paired measurements and reproduce the summary and labeled figure."""
import argparse
import json
from pathlib import Path
from statistics import median

WALL = "wall_ns"
RSS = "peak_rss_kib"
ORDER = ("generation", "encoding", "solving", "proof_assembly", "checker", "lookup", "total")
LABELS = {
    "generation": "Lean path generation",
    "encoding": "Typed SMT-LIB encoding",
    "solving": "cvc5 solve",
    "proof_assembly": "Lean proof assembly",
    "checker": "Lean proof replay",
    "lookup": "Warm receipt lookup",
    "total": "Entire pipeline",
}
SUBJECTS = {"increment_reference": "Reference", "increment_fault": "+2 fault"}


def bounds(values):
    return {"count": len(values), "min": min(values), "median": median(values), "max": max(values)}


def summarize(raw, plan):
    assert raw["baseline"] == plan["baseline"]
    expected = {(name, number, mode) for name in plan["cases"] for number in range(plan["blocks"])
                for mode in ("cold", "warm")}
    rows = {(row["subject"], row["block"], row["mode"]): row for row in raw["samples"]}
    assert expected == set(rows) and len(rows) == len(raw["samples"])
    per_subject = {}
    for name, spec in plan["cases"].items():
        current = {}
        for block in range(plan["blocks"]):
            cold = rows[(name, block, "cold")]
            warm = rows[(name, block, "warm")]
            assert not cold["cache_hit"] and warm["cache_hit"] and cold["receipt"] == warm["receipt"]
            assert cold["receipt"]["solver"] == spec["solver"] and cold["receipt"]["evidence"] == spec["proof"]
            assert cold["receipt"]["witness"] == spec["witness"]
        for mode in ("cold", "warm"):
            observations = [rows[(name, block, mode)] for block in range(plan["blocks"])]
            phases = set(ORDER[:5] if mode == "cold" else ("lookup",))
            assert all(set(row["phases"]) == phases for row in observations)
            for row in observations:
                assert sum(phase[WALL] for phase in row["phases"].values()) <= row["total"][WALL]
            current[mode] = {
                phase: {metric: bounds([(row["total"] if phase == "total" else row["phases"][phase])[metric]
                                         for row in observations])
                        for metric in (WALL, RSS)}
                for phase in ORDER if phase in (phases | {"total"})
            }
        first = rows[(name, 0, "cold")]
        for block in range(plan["blocks"]):
            other = rows[(name, block, "cold")]
            assert other["artifact_sizes"] == first["artifact_sizes"] and other["receipt"] == first["receipt"]
        current["ratios"] = bounds([rows[(name, block, "cold")]["total"][WALL] /
                                    rows[(name, block, "warm")]["total"][WALL] for block in range(plan["blocks"])])
        current["artifact_sizes"] = first["artifact_sizes"]
        current["dispositions"] = {"solver": spec["solver"], "independent_evidence": spec["proof"],
                                   "cold_hits": 0, "warm_hits": plan["blocks"]}
        per_subject[name] = current
    return {"recorded_pipelines": len(rows), "paired_blocks": plan["blocks"],
            "conditions": per_subject, "controls": raw["controls"], "resource_cpu": raw["cpu"]}


def chart(summary, path):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    matplotlib.rcParams["svg.hashsalt"] = "vcg-phase-benchmark"
    figure, axis = plt.subplots(figsize=(9.5, 4.8))
    positions = list(range(len(ORDER)))
    colors = {"increment_reference": "#174875", "increment_fault": "#ad4a16"}
    modes = {"cold": 0.11, "warm": 0.31}
    for index, (name, label) in enumerate(SUBJECTS.items()):
        sign = 1 if index == 0 else -1
        for mode, shift in modes.items():
            for phase, dots in summary["conditions"][name][mode].items():
                values = dots[WALL]
                point, minimum, maximum = [values[key] / 1e6 for key in ("median", "min", "max")]
                visible_label = f"{label}, {mode}" if phase == "total" else "_nolegend_"
                axis.errorbar(point, positions[ORDER.index(phase)] + sign * shift,
                              xerr=[[point - minimum], [maximum - point]], fmt="o" if mode == "cold" else "s",
                              color=colors[name], capsize=3, markersize=4, label=visible_label,
                              markerfacecolor=colors[name] if mode == "cold" else "white")
    axis.set_title("Matched scalar verification phases", loc="left", pad=11, fontsize=14, weight="bold")
    axis.set_yticks(positions, labels=[LABELS[x] for x in ORDER])
    axis.set_ylim(-0.55, len(ORDER) - 0.45)
    axis.invert_yaxis()
    axis.set_xscale("log")
    axis.set_xlabel("Wall time per command (ms, logarithmic scale)")
    axis.grid(axis="x", alpha=.22, which="both")
    for outline in ("top", "right", "left"):
        axis.spines[outline].set_visible(False)
    axis.legend(frameon=False, fontsize=8, loc="upper center", bbox_to_anchor=(.51, -.2), ncols=2)
    figure.text(.21, .06, "Markers show medians and whiskers show min–max across eight matched blocks per subject.",
                fontsize=8)
    figure.subplots_adjust(left=.25, bottom=.31, right=.97, top=.9)
    figure.savefig(path, metadata={"Date": None})
    # Matplotlib emits trailing spaces in multiline SVG path attributes.
    path.write_text("\n".join(line.rstrip() for line in path.read_text().splitlines()) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("raw", "preregister", "summary", "chart"):
        parser.add_argument(flag, type=Path)
    args = parser.parse_args()
    result = summarize(json.loads(args.raw.read_bytes()), json.loads(args.preregister.read_bytes()))
    args.summary.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    chart(result, args.chart)


if __name__ == "__main__":
    main()
