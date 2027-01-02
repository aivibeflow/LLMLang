#!/usr/bin/env python3
"""Summarize lossless nanosecond histograms with paired process-level intervals."""

import argparse
from collections import defaultdict
import gzip
import json
import math
from pathlib import Path
import random
from statistics import median

from run import MODES, RESOURCES


def quantile(histogram, fraction):
    rank = math.ceil(sum(count for _, count in histogram) * fraction)
    total = 0
    for value, count in histogram:
        total += count
        if total >= rank:
            return value
    return None


def interval(values, seed):
    """Percentile bootstrap of the median across independent process repeats."""
    if not values:
        return None
    rng = random.Random(seed)
    resamples = sorted(median(rng.choices(values, k=len(values))) for _ in range(1500))
    return {
        "median": median(values), "low": resamples[37], "high": resamples[1462],
        "processes": len(values),
    }


def properties(row):
    return tuple(row[key] for key in ("resource", "variant", "size", "medium", "workers", "depth", "phase"))


def measurements(row):
    completed = row["completed"]
    return {
        "cpu_ns_per_completed": row["worker_cpu_ns"] / completed if completed else None,
        "completed_per_second": completed * 1e9 / row["elapsed_ns"],
        "refused_share": row["refused"] / row["offered"],
        "charged": row["charge"],
        "overshoot": None if row["charge"] is None or row["mode"] != "limits"
        else max(0, row["charge"] - row["cap"]),
        "peak_logical_live_bytes": row["peak_logical_live_bytes"],
        "offered": row["offered"],
        **{
            f"{name}_p{percent}": quantile(values, percent / 100)
            for name, values in row["latency_histograms_ns"].items()
            for percent in (50, 95, 99)
            if values
        },
    }


def load_summary(directory):
    manifest = json.loads((directory / "manifest.json").read_text())
    groups = defaultdict(list)
    with gzip.open(directory / "runs.jsonl.gz", "rt", encoding="utf-8") as stream:
        for line in stream:
            row = json.loads(line)
            groups[properties(row)].append(row)
    assert set(RESOURCES) - {"combined"} <= set(key[0] for key in groups) <= set(RESOURCES)
    assert sum(map(len, groups.values())) == manifest["process_runs"]
    result = []
    rng = random.Random(26026)
    for key, rows in sorted(groups.items()):
        resource, variant, size, medium, workers, depth, phase = key
        cell = dict(resource=resource, variant=variant, size=size, medium=medium,
                    workers=workers, depth=depth, phase=phase, cap=rows[0]["cap"],
                    metric_unit=rows[0]["metric_unit"], modes={}, contrasts={})
        by_block = defaultdict(dict)
        for row in rows:
            by_block[row["block"]][row["mode"]] = measurements(row)
        assert all(set(block) == set(MODES) for block in by_block.values())
        for mode in MODES:
            mode_rows = [row for row in rows if row["mode"] == mode]
            population = defaultdict(int)
            for row in mode_rows:
                for label, values in row["latency_histograms_ns"].items():
                    population[label] += sum(count for _, count in values)
            metric_values = defaultdict(list)
            for block in by_block.values():
                for metric, value in block[mode].items():
                    if value is not None:
                        metric_values[metric].append(value)
            cell["modes"][mode] = {
                "counts": {key: sum(row[key] for row in mode_rows) for key in ("offered", "completed", "refused")},
                "latency_population": dict(population),
                "estimates": {
                    name: interval(values, rng.getrandbits(64))
                    for name, values in sorted(metric_values.items())
                    if not name.endswith("_p99") or population[name[:-4]] >= 10_000
                },
                "max_overshoot": max(metric_values.get("overshoot", []), default=None),
            }
        if phase == "fixed":
            for label, base, changed in (("metering", "off", "metrics"), ("enforcement", "metrics", "limits")):
                cell["contrasts"][label] = {
                    metric: interval([block[changed][metric] - block[base][metric]
                                      for block in by_block.values()], rng.getrandbits(64))
                    for metric in ("cpu_ns_per_completed", "completed_per_second", "accepted_total_p50", "accepted_total_p99")
                }
        result.append(cell)
    return {"manifest": manifest, "cells": result, "summary_kind": "median of per-process estimates"}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("data", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    data = load_summary(args.data)
    args.output.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
