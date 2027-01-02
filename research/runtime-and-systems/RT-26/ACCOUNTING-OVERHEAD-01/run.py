#!/usr/bin/env python3
"""Run paired repetitions of the native RT-26 prototype and retain exact histograms."""

import argparse
from collections import Counter
from dataclasses import asdict, dataclass
import gzip
import hashlib
import json
import os
from pathlib import Path
import platform
import random
import subprocess
import tempfile


HERE = Path(__file__).resolve().parent
RESOURCES = ("cpu", "memory", "file", "network", "switches", "counters", "combined")
MODES = ("off", "metrics", "limits")
NONBINDING = 1 << 62


@dataclass(frozen=True)
class Operation:
    resource: str
    variant: str
    size: int
    medium: str = "default"

    @property
    def flag(self):
        return {"pwrite": 0, "tcp": 1}.get(self.variant, 3)

    @property
    def unit(self):
        return {
            "cpu": "cpu_ns", "memory": "allocated_bytes", "file": "logical_bytes",
            "network": "delivered_bytes", "switches": "dispatches",
            "counters": "minor_faults", "combined": "logical_read_bytes",
        }[self.resource]

    @property
    def known_amount(self):
        return self.size if self.resource in ("memory", "file", "network", "combined") else 1


PRIMARY = (
    Operation("cpu", "arithmetic", 512),
    Operation("memory", "malloc_touch_free", 64),
    Operation("file", "pread", 128, "tmpfs"),
    Operation("network", "udp", 64),
    Operation("switches", "synthetic_dispatch", 1),
    Operation("counters", "getrusage_minor_faults", 4096),
)
ALTERNATES = (
    Operation("cpu", "arithmetic", 8192),
    Operation("memory", "malloc_touch_free", 4096),
    Operation("file", "pread", 4096, "tmpfs"),
    Operation("file", "pwrite", 4096, "page_cache"),
    Operation("network", "udp", 1200),
    Operation("network", "tcp", 4096),
    Operation("switches", "synthetic_dispatch", 128),
    Operation("counters", "getrusage_minor_faults", 16384),
)


def output(command):
    return subprocess.check_output(command, text=True).strip()


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_case(binary, op, mode, workers, depth, rounds, cap, path):
    command = [
        binary, RESOURCES.index(op.resource), MODES.index(mode), op.size,
        rounds, workers, depth, op.flag, cap, path,
    ]
    rows = output([str(value) for value in command]).splitlines()
    header, *totals = rows[-1].split(",")
    if header != "result" or len(rows) != workers * rounds + 1:
        raise ValueError("unexpected sample count")
    elapsed, cpu, charge, completed, peak, checksum, combined_cpu, combined_faults = map(int, totals)
    hist = {key: Counter() for key in ("accepted_total", "refused_total", "admit", "settle")}
    for row in rows[:-1]:
        accepted, total, admit, settle = map(int, row.split(","))
        hist["accepted_total" if accepted else "refused_total"][total] += 1
        hist["admit"][admit] += 1
        if accepted:
            hist["settle"][settle] += 1
    assert hist["accepted_total"].total() == completed
    return {
        "elapsed_ns": elapsed, "worker_cpu_ns": cpu, "charge": charge if mode != "off" else None,
        "completed": completed, "refused": workers * rounds - completed,
        "peak_logical_live_bytes": peak if mode != "off" and op.resource in ("memory", "combined") else None,
        "combined_observations": {
            "cpu_ns": combined_cpu, "minor_faults": combined_faults,
            "allocated_bytes": completed * op.size, "logical_read_bytes": completed * op.size,
            "delivered_bytes": completed * op.size, "dispatches": completed,
        } if mode != "off" and op.resource == "combined" else None,
        "checksum": checksum, "latency_histograms_ns": {key: sorted(values.items()) for key, values in hist.items()},
    }


def create_file(path):
    path.write_bytes(b"\x5a" * (8 * 2 * 4096))


def get_config_path(file):
    path = Path(file)
    return path.read_text().strip() if path.exists() else None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--repetitions", type=int, default=30)
    parser.add_argument("--rounds", type=int, default=360)
    parser.add_argument("--seed", type=int, default=260765)
    parser.add_argument("--compiler", default="gcc")
    parser.add_argument("--primary-only", action="store_true")
    args = parser.parse_args()
    assert min(args.repetitions, args.rounds) >= 1
    workers = min(4, len(os.sched_getaffinity(0)))
    rng = random.Random(args.seed)
    args.output.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="rt26-bench-") as scratch, tempfile.TemporaryDirectory(
        prefix="rt26-bench-", dir="/dev/shm"
    ) as memory_disk:
        binary = Path(scratch, "bench")
        flags = ["-O3", "-std=c11", "-pthread", "-Wall", "-Wextra", "-Werror"]
        subprocess.run([args.compiler, *flags, HERE / "bench.c", "-o", binary], check=True)
        paths = {"default": "-", "tmpfs": Path(memory_disk, "data"), "page_cache": Path(scratch, "data")}
        for key in ("tmpfs", "page_cache"):
            create_file(paths[key])

        capabilities = {
            word: int(reason) for word, reason in
            (line.split() for line in output([str(binary), "probe"]).splitlines())
        }
        cases = []
        for op in PRIMARY:
            for n in sorted({1, workers}):
                cases.append((op, n, 2, "fixed"))
                cases.append((op, n, 2, "pressure"))
            if not args.primary_only:
                cases.append((op, workers, 8, "fixed"))
        if not args.primary_only:
            for op in ALTERNATES:
                for n in sorted({1, workers}):
                    cases.append((op, n, 2, "fixed"))

        if not args.primary_only:
            for n in sorted({1, workers}):
                combined = Operation("combined", "read_compute_udp", 4096, "tmpfs")
                cases.append((combined, n, 2, "fixed"))
                cases.append((combined, n, 2, "pressure"))

        limits = {}
        for op, n, depth, phase in cases:
            if phase != "pressure":
                continue
            if op.resource in ("cpu", "counters"):
                pilots = [run_case(binary, op, "metrics", n, depth, args.rounds, NONBINDING,
                                   paths[op.medium])["charge"] for _ in range(3)]
                cap = max(1, sorted(pilots)[1] // 2)
                limits[(op.resource, n)] = (cap, pilots)
            else:
                limits[(op.resource, n)] = (n * args.rounds * op.known_amount // 2, [])

        sequence = [(case, repetition) for case in cases for repetition in range(args.repetitions)]
        rng.shuffle(sequence)
        recorded = 0
        with gzip.open(args.output / "runs.jsonl.gz", "wt", encoding="utf-8") as stream:
            for block, ((op, n, depth, phase), repetition) in enumerate(sequence):
                if phase == "pressure":
                    cap, pilots = limits[(op.resource, n)]
                else:
                    cap, pilots = NONBINDING, []
                order = list(MODES)
                rng.shuffle(order)
                paired = []
                for index, mode in enumerate(order):
                    result = run_case(binary, op, mode, n, depth, args.rounds, cap, paths[op.medium])
                    paired.append(result)
                    row = {
                        **asdict(op), "metric_unit": op.unit, "phase": phase, "workers": n,
                        "depth": depth, "block": block, "repetition": repetition, "mode": mode,
                        "order": index, "offered": n * args.rounds, "cap": cap, "pilot_charges": pilots,
                        **result,
                    }
                    if phase == "fixed" or mode != "limits":
                        assert row["completed"] == row["offered"], row
                    elif op.resource not in ("cpu", "counters"):
                        assert row["charge"] <= cap and row["refused"] > 0, row
                    stream.write(json.dumps(row, separators=(",", ":")) + "\n")
                    recorded += 1
                if phase == "fixed":
                    assert len({row["checksum"] for row in paired}) == 1, paired
        fs = {k: output(["stat", "-f", "-c", "%T", str(paths[k])]) for k in ("tmpfs", "page_cache")}
        metadata = {
            "artifact_kind": "hosted_native_prototype",
            "experiment_base": output(["git", "-C", str(HERE), "rev-parse", "HEAD"]),
            "source_sha256": {f: sha(HERE / f) for f in ("bench.c", "run.py")},
            "compiler": output([args.compiler, "--version"]).splitlines()[0], "flags": flags,
            "python": platform.python_version(), "libc": platform.libc_ver(),
            "kernel": platform.release(), "architecture": platform.machine(),
            "cpu_model": next((line.partition(":")[2].strip()
                               for line in Path("/proc/cpuinfo").read_text().splitlines()
                               if line.startswith("model name")), None),
            "affinity": sorted(os.sched_getaffinity(0)),
            "cgroup_cpu_max": get_config_path("/sys/fs/cgroup/cpu.max"),
            "filesystem": fs, "network": "IPv4 loopback",
            "perf_event_open_errno": capabilities,
            "perf_event_paranoid": get_config_path("/proc/sys/kernel/perf_event_paranoid"),
            "seed": args.seed, "repetitions": args.repetitions, "rounds_per_worker": args.rounds,
            "worker_warmup_operations": 16, "paired_cells": len(cases), "process_runs": recorded,
            "raw_data_sha256": sha(args.output / "runs.jsonl.gz"),
        }
        (args.output / "manifest.json").write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n")
    print(f"Recorded {recorded} processes across {len(cases)} paired cells")


if __name__ == "__main__":
    main()
