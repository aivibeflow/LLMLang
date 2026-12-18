#!/usr/bin/env python3
"""Replay RT-19 process recovery and native generation schedules on a new host."""

import argparse
from collections import Counter
import json
from pathlib import Path
import platform
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
RT19 = "research/toolchain-and-collaboration/RT-19"
CRASH = "sqlite-git-crash-recovery"
GENERATION = "GENERATION-PUBLICATION-01"


def read(path):
    return json.loads(path.read_text())


def invoke(root, name, option):
    output = root / f"{name}.json"
    command = [sys.executable, "-B", f"{RT19}/{name}/run.py", *option, str(output)]
    result = subprocess.run(command, cwd=root, capture_output=True, text=True, timeout=150)
    if result.returncode:
        raise RuntimeError(result.stderr or result.stdout)
    return read(output)


def compare_generation(receipt):
    summaries = {}
    for row in receipt["cases"]:
        counts = summaries.setdefault(row["policy"], Counter())
        counts[row["outcome"]] += 1
        counts["retirement_deferred"] += row["retirement_deferred"]
    assert len(receipt["cases"]) == 133
    for policy, expected in receipt["counts"].items():
        assert summaries[policy] == Counter({key: count for key, count in expected.items() if count})
    assert summaries["leased"]["inconsistent"] == summaries["leased"]["unavailable"] == 0


def sqlite_version():
    with sqlite3.connect(":memory:") as db:
        return db.execute("select sqlite_version(), sqlite_source_id()").fetchone()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="rt19-native-replay-") as directory:
        root = Path(directory)
        archive = root / "source.tar"
        with archive.open("wb") as stream:
            subprocess.run(["git", "archive", BASELINE, "research"], stdout=stream, check=True)
        subprocess.run(["tar", "-xf", str(archive), "-C", str(root)], check=True)
        crash = invoke(root, CRASH, ["--output"])
        generation = invoke(root, GENERATION, [])
        tracked_crash = read(root / RT19 / CRASH / "results.json")
        tracked_generation = read(root / RT19 / GENERATION / "evidence.json")
    compare_generation(generation)
    assert crash["controls"] == tracked_crash["controls"]
    assert len(crash["cases"]) == 8
    assert crash["cases"] == tracked_crash["cases"]
    assert generation == tracked_generation
    args.output.write_text(json.dumps({
        "baseline": BASELINE, "platform": platform.platform(),
        "sqlite": sqlite_version(), "crash": crash, "generation": generation,
        "matches_archived_cases": True,
    }, indent=2) + "\n")


if __name__ == "__main__":
    main()
