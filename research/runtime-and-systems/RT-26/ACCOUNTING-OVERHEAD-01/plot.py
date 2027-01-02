#!/usr/bin/env python3
"""Render the recorded RT-26 comparisons as PNG and SVG."""

import argparse
from collections import defaultdict
import json
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.ticker import PercentFormatter

from run import MODES, PRIMARY, Operation, sha


LABELS = {"off": "Off", "metrics": "Metrics", "limits": "Metrics + limits"}
COLORS = {"off": "#34485c", "metrics": "#117b75", "limits": "#ad491b"}
RESOURCE_LABELS = {
    "cpu": "CPU time",
    "memory": "Memory and allocation",
    "file": "Logical file I/O",
    "network": "IPv4 loopback I/O",
    "switches": "Synthetic task dispatch",
    "counters": "Software counters: minor page faults",
    "combined": "Combined native workload",
}
plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 9, "svg.hashsalt": "rt26-accounting"})


def label(cell):
    return f'{cell["workers"]}w · d{cell["depth"]}'


def variant_label(cell):
    return f'{cell["variant"].replace("_", " ")}\n{cell["size"]} · {label(cell)}'


def grouped(ax, cells, variant, metric, unit, scale=1):
    width = 0.23
    for index, mode in enumerate(MODES):
        for i, cell in enumerate(cells):
            estimate = cell["modes"][mode]["estimates"].get(metric)
            x = i + (index - 1) * width
            if estimate is None:
                ax.text(x, 0, "n/a", rotation=90, ha="center", va="bottom", fontsize=7)
                continue
            center = estimate["median"]
            errs = [[max(0, center - estimate["low"]) / scale],
                    [max(0, estimate["high"] - center) / scale]]
            ax.bar(x, center / scale, width, color=COLORS[mode], yerr=errs, capsize=2,
                   error_kw={"linewidth": 0.8})
    ax.set(xticks=range(len(cells)), xticklabels=[variant(cell) for cell in cells], ylabel=unit)
    ax.grid(axis="y", alpha=0.22)
    ax.set_axisbelow(True)


def save(fig, directory, stem):
    for suffix in ("png", "svg"):
        metadata = {"Date": None} if suffix == "svg" else None
        path = directory / f"{stem}.{suffix}"
        fig.savefig(path, dpi=150, metadata=metadata)
        if suffix == "svg":
            lines = path.read_text(encoding="utf-8").splitlines()
            path.write_text("\n".join(line.rstrip() for line in lines) + "\n", encoding="utf-8")
    plt.close(fig)


def legend(fig):
    handles = [plt.Rectangle((0, 0), 1, 1, color=COLORS[mode], label=LABELS[mode]) for mode in MODES]
    fig.legend(handles=handles, loc="upper right", ncol=3, bbox_to_anchor=(0.99, 0.98), frameon=False)


def figure_resource(cells, op, manifest, directory):
    fixed = [c for c in cells if c["phase"] == "fixed" and c["size"] == op.size and c["variant"] == op.variant]
    fixed.sort(key=lambda c: (c["workers"], c["depth"]))
    pressure = sorted((c for c in cells if c["phase"] == "pressure"), key=lambda c: c["workers"])
    fig, axes = plt.subplots(2, 3, figsize=(12, 7.2))
    fig.suptitle(RESOURCE_LABELS[op.resource], x=0.08, ha="left", fontsize=15, fontweight="bold")
    legend(fig)
    axes[0, 0].set_title("CPU cost · fixed work")
    grouped(axes[0, 0], fixed, label, "cpu_ns_per_completed", "worker CPU ns / completed operation")
    axes[0, 1].set_title("Throughput · fixed work")
    grouped(axes[0, 1], fixed, label, "completed_per_second", "million completed operations / s", 1e6)
    axes[0, 2].set_title("Accepted latency p50 · fixed work")
    grouped(axes[0, 2], fixed, label, "accepted_total_p50", "operation latency (ns)")
    axes[1, 0].set_title("Accepted latency p99 · fixed work")
    grouped(axes[1, 0], fixed, label, "accepted_total_p99", "operation latency (ns)")
    tail = [c["modes"][mode]["estimates"]["accepted_total_p99"]["median"]
            for c in fixed for mode in MODES if "accepted_total_p99" in c["modes"][mode]["estimates"]]
    if tail and min(tail) > 0 and max(tail) > 20 * min(tail):
        axes[1, 0].set_yscale("log")
        axes[1, 0].set_ylabel("operation latency (ns, log scale)")
    axes[1, 1].set_title("Throughput · binding limit")
    grouped(axes[1, 1], pressure, label, "completed_per_second", "million completed operations / s", 1e6)
    axes[1, 2].set_title("Refusals · binding limit")
    grouped(axes[1, 2], pressure, label, "refused_share", "share of offered operations")
    axes[1, 2].yaxis.set_major_formatter(PercentFormatter(xmax=1))
    fig.text(0.02, 0.018, f"Linux x86-64 native prototype · {manifest['repetitions']} processes per mode and cell · "
             "medians with paired-run bootstrap intervals for contrasts, per-mode intervals shown here · w workers, d ledger depth",
             fontsize=7)
    fig.tight_layout(rect=(0.01, 0.04, 0.99, 0.93), h_pad=2.0)
    save(fig, directory, f"overhead-{op.resource}")


def figure_details(data, directory):
    manifest = data["manifest"]
    fig, axes = plt.subplots(2, 3, figsize=(13, 7.6))
    for axis, op in zip(axes.flat, PRIMARY):
        rows = [c for c in data["cells"] if c["resource"] == op.resource and c["phase"] == "fixed" and c["depth"] == 2]
        rows.sort(key=lambda c: (c["variant"], c["size"], c["workers"]))
        axis.set_title(RESOURCE_LABELS[op.resource])
        grouped(axis, rows, variant_label, "cpu_ns_per_completed", "worker CPU ns / operation")
        axis.tick_params(axis="x", labelrotation=20, labelsize=6)
    legend(fig)
    fig.suptitle("Cost across operation sizes and provider variants", x=0.04, ha="left",
                 fontsize=15, fontweight="bold")
    fig.text(0.02, 0.016, f"Medians and 95% intervals · {manifest['repetitions']} processes per mode and cell · each panel has its own scale", fontsize=8)
    fig.tight_layout(rect=(0.01, 0.05, 0.99, 0.93), h_pad=2.4)
    save(fig, directory, "operation-scaling")


def figure_pressure(data, directory):
    rows = [cell for cell in data["cells"] if cell["phase"] == "pressure"]
    grouped_rows = defaultdict(list)
    for row in rows:
        grouped_rows[row["resource"]].append(row)
    fig, axes = plt.subplots(2, 3, figsize=(12, 6.3))
    for axis, op in zip(axes.flat, PRIMARY):
        cells = sorted(grouped_rows[op.resource], key=lambda cell: cell["workers"])
        x = range(len(cells))
        charged = [c["modes"]["limits"]["estimates"]["charged"]["median"] for c in cells]
        max_over = [c["modes"]["limits"]["max_overshoot"] for c in cells]
        bars = axis.bar(x, [a / c["cap"] for a, c in zip(charged, cells)], 0.5, color=COLORS["limits"])
        axis.axhline(1, linestyle="--", color="#252525", linewidth=1)
        axis.set(title=RESOURCE_LABELS[op.resource], xticks=list(x),
                 xticklabels=[f"{c['workers']} worker(s)" for c in cells], ylabel="charged / configured limit")
        axis.set_ylim(0, max(1.22, max(a / c["cap"] for a, c in zip(charged, cells)) + 0.22))
        for bar, value in zip(bars, max_over):
            axis.text(bar.get_x() + bar.get_width() / 2, bar.get_height() + 0.05,
                      f"max excess: {value:,}", ha="center", fontsize=7)
    fig.suptitle("Limit fidelity under a fixed offered workload", x=0.04, ha="left",
                 fontsize=15, fontweight="bold")
    fig.text(0.02, 0.018, "Dashed line is the configured cap. Labels show maximum observed excess in each metric's native unit.",
             fontsize=8)
    fig.tight_layout(rect=(0.01, 0.05, 0.99, 0.94), h_pad=2.2)
    save(fig, directory, "limit-fidelity")


def figure_controls(controls, directory):
    migration = json.loads((controls / "migration-sample.json").read_text())["O3"]
    cancelled = json.loads((controls / "cancellation.json").read_text())["cases"]
    fig, (cpu, io) = plt.subplots(1, 2, figsize=(11, 4.3))
    names = ("migrate-alone", "migrate-with-peer", "migrate-cancel", "stay-with-peer")
    task = [(migration[name]["first_task_ns"] + migration[name]["second_task_ns"]) / 1e6
            for name in names]
    span = [migration[name]["origin_span_ns"] / 1e6 for name in names]
    cpu.bar([i - 0.18 for i in range(len(names))], task, 0.36, color=COLORS["metrics"],
            label="Same-worker slices")
    cpu.bar([i + 0.18 for i in range(len(names))], span, 0.36, color=COLORS["off"],
            label="Origin worker span")
    cpu.set(xticks=range(len(names)), xticklabels=[n.replace("-", " ", 1) for n in names],
            ylabel="CPU time (ms)", title="CPU attribution · migration control")
    cpu.tick_params(axis="x", labelrotation=15)
    cpu.legend(frameon=False)
    cases = ("cancel_only", "both_ready_cancel_first", "both_ready_data_first")
    spent = [cancelled[name]["spent"] for name in cases]
    released = [cancelled[name]["released"] for name in cases]
    io.bar(range(len(cases)), spent, color=COLORS["limits"], label="Committed at terminal")
    io.bar(range(len(cases)), released, bottom=spent, color=COLORS["metrics"],
           label="Released at terminal")
    io.axhline(4, color="#303030", linestyle="--", linewidth=1, label="Held before terminal")
    io.set(xticks=range(len(cases)), xticklabels=["Cancel only", "Cancel first", "Data first"],
           ylabel="Logical bytes", title="Read settlement · cancellation control")
    io.set_ylim(0, 5.6)
    io.legend(frameon=False, fontsize=8)
    for axis in (cpu, io):
        axis.grid(axis="y", alpha=0.24)
        axis.set_axisbelow(True)
    fig.text(0.02, 0.02, "Independent semantic controls from this host. These cases do not measure overhead.",
             fontsize=8)
    fig.tight_layout(rect=(0.01, 0.065, 0.99, 0.99))
    save(fig, directory, "attribution-and-settlement-controls")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("summary", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--controls", type=Path)
    args = parser.parse_args()
    data = json.loads(args.summary.read_text())
    args.output.mkdir(parents=True, exist_ok=True)
    figures = {}
    for op in PRIMARY:
        cells = [cell for cell in data["cells"] if cell["resource"] == op.resource]
        figure_resource(cells, op, data["manifest"], args.output)
    combined_rows = [cell for cell in data["cells"] if cell["resource"] == "combined"]
    if combined_rows:
        figure_resource(combined_rows, Operation("combined", "read_compute_udp", 4096),
                        data["manifest"], args.output)
    figure_details(data, args.output)
    figure_pressure(data, args.output)
    if args.controls:
        figure_controls(args.controls, args.output)
    for path in sorted(args.output.glob("*")):
        if path.suffix in (".svg", ".png"):
            figures[path.name] = sha(path)
    (args.output / "manifest.json").write_text(json.dumps(
        {"matplotlib": matplotlib.__version__, "summary_sha256": sha(args.summary), "figures": figures},
        indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
