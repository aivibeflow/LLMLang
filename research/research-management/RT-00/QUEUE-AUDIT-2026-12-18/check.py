#!/usr/bin/env python3
"""Check archived queue identities and rerun selected underlying fixtures."""

import argparse
from fractions import Fraction
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

MAIN = "9176a0144c43833b77511af6c1c71bdcea6d6797"
CENSUS = "research/quality-audit/2026-11-23-root-census-observations.json"
RT04 = "research/PROTOTYPES/RT-04-01"
GRAPH = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
CLI = "research/PROTOTYPES/CLI-WORKLOADS-01/run.py"
CASES = {
    "S1-model": (RT04, ["-m", "unittest", "-v", "test_rt04_durable_receipts"]),
    "S1-native": (RT04, ["sqlite_durable_receipts_probe.py"]),
    "S3-model": (RT04, ["-m", "unittest", "-v", "test_rt04_backup_outcomes"]),
    "S3-native": (RT04, ["sqlite_backup_outcomes_probe.py"]),
    "R2-R7-spg": (GRAPH, ["-m", "unittest", "-v", "tests.test_spg_ordered_lowering",
                        "tests.test_spg_representation"]),
    "R3-observation": (RT04, ["-m", "unittest", "-v", "test_rt03_rt04_cross_profile",
                            "test_rt03_differential"]),
    "R8-python": (".", [CLI, "--reference", "python"]),
    "R8-c": (".", [CLI, "--reference", "c"]),
}


def git(*args):
    return subprocess.check_output(["git", *args])


def exact_blob(data):
    return hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()


def check_cache_estimate(revision):
    path = "research/COMPILATION-CACHE-SPEEDUP-ESTIMATE.md"
    report = git("show", f"{revision}:{path}").decode()
    shares = re.findall(r"(?m)^\| (?!\*\*)[^|]+ \| (\d+)% \|$", report)
    hit_rows = re.findall(r"(?m)^\| [^|]+ \| (\d+)% \| (\d+)% \| (\d+)% \|$", report)
    assert len(shares) == len(hit_rows) == 9 and sum(map(int, shares)) == 100
    avoided = [sum(int(share) * int(hit) for share, hit in zip(shares, column))
               for column in zip(*hit_rows)] + [0]
    speedups = [[f"{float(Fraction(10000, 10000 - value + fee)):.2f}"
                 for fee in (100, 200, 400)] for value in avoided]
    shown = re.findall(r"(?m)^\| [^|]+ \| ([\d.]+)% \| ([\d.]+)× \| ([\d.]+)× \| ([\d.]+)× \|$", report)
    assert len(shown) == 4
    for value, row, (reported, *cells) in zip(avoided, speedups, shown):
        assert Fraction(reported) == Fraction(value, 100) and row == cells
    return {"avoided_basis_points": avoided, "speedups": speedups}


def source_checks(census):
    archived = census["baseline_commit"]
    filenames = git("ls-tree", "-r", "-z", "--name-only", MAIN, "--", "research").decode().split("\0")
    reviewed = []
    for item in census["review_queue"]:
        data = git("show", f"{archived}:{item['path']}")
        assert exact_blob(data) == item["blob"]
        name = PurePosixPath(item["path"]).name
        matches = [path for path in filenames if PurePosixPath(path).name == name]
        navigation = {path: exact_blob(git("show", f"{MAIN}:{path}")) for path in matches}
        reviewed.append({**item, "archived_bytes": len(data), "navigation": navigation})
    assert len({item["path"] for item in reviewed}) == len(reviewed) == 24
    crosswalk = "3fb0a1ac8f652cacf21c486b1b0cc26789b2ad2f"
    paths = git("ls-tree", "-r", "--name-only", crosswalk, "--", "research").decode().splitlines()
    broad = {p for p in paths if re.search(r"SCENARIO-\d+", p, re.I)}
    strict = {p for p in broad if re.match(r"research/RESEARCH-SCENARIO-\d+", p, re.I)}
    return {
        "archived_baseline": archived,
        "navigation_baseline": MAIN,
        "queue": reviewed,
        "O7_cache_estimate": check_cache_estimate(archived),
        "R4_crosswalk": {"revision": crosswalk, "broad": len(broad), "strict": len(strict),
                         "broad_only": sorted(broad - strict)},
    }


def replay(revision):
    with TemporaryDirectory(prefix="rt00-queue-") as directory:
        archive = Path(directory) / "input.tar"
        root = Path(directory) / "checkout"
        root.mkdir()
        with archive.open("wb") as stream:
            subprocess.run(["git", "archive", revision], stdout=stream, check=True)
        subprocess.run(["tar", "-xf", str(archive), "-C", str(root)], check=True)
        results = {}
        for case, (path, args) in CASES.items():
            run = subprocess.run([sys.executable, "-B", *args], cwd=root / path,
                                 capture_output=True, text=True, timeout=120,
                                 env={**os.environ, "PYTHONHASHSEED": "1"})
            results[case] = {"cwd": path, "args": args, "status": run.returncode,
                             "stdout": run.stdout, "stderr": run.stderr}
        return {"revision": revision, "python": platform.python_version(),
                "platform": platform.platform(),
                "cc": subprocess.check_output(["cc", "--version"], text=True).splitlines()[0],
                "cases": results}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--replay", action="store_true")
    args = parser.parse_args()
    census = json.loads(git("show", f"{MAIN}:{CENSUS}"))
    result = replay(census["baseline_commit"]) if args.replay else source_checks(census)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
