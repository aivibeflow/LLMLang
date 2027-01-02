#!/usr/bin/env python3
"""Plot shared cgroup memory and available workspace using raw 15-second samples."""
import argparse
import csv
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as pyplot

parser = argparse.ArgumentParser()
parser.add_argument("samples", type=Path)
parser.add_argument("output", type=Path)
args = parser.parse_args()
with args.samples.open() as stream:
    rows = [{key: int(value) for key, value in row.items()} for row in csv.DictReader(stream)]
if len(rows) < 2:
    parser.error("at least two samples are required")

origin = rows[0]["epoch"]
minutes = [(row["epoch"] - origin) / 60 for row in rows]
gib = 1024 ** 3
matplotlib.rcParams["svg.hashsalt"] = "rt38-x64-m0-full-refinement-wave-01"
figure, (memory, disk) = pyplot.subplots(2, 1, figsize=(8.4, 5.2), sharex=True, layout="constrained")
memory.plot(minutes, [row["memory_current_bytes"] / gib for row in rows], color="#124c78", label="Current")
memory.plot(minutes, [row["memory_peak_bytes"] / gib for row in rows], color="#865820", label="Lifetime cgroup peak")
memory.axhline(16, color="#752033", linestyle="--", label="Cgroup limit")
memory.set_ylabel("Shared memory (GiB)")
memory.legend(loc="lower right", frameon=False, ncols=3)
disk.plot(minutes, [row["available_disk_bytes"] / gib for row in rows], color="#246d52")
disk.set_ylabel("Workspace free (GiB)")
disk.set_xlabel("Elapsed minutes from launcher start")
for axis in (memory, disk):
    axis.grid(alpha=0.2)
figure.savefig(args.output, metadata={"Date": None})
