"""Replay the current RT-13, RT-19, and RT-32 evidence at normal entry points."""

import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import os
import platform
import sqlite3
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
PYTHON = sys.executable
LOCALE = {"LC_ALL": "C", "PYTHONHASHSEED": "1"}


def replay(source, arguments, archived, output, *, file=False, offline=False):
    path = ROOT / source
    expected = subprocess.check_output(["git", "show", f"{BASELINE}:{source}"], cwd=ROOT)
    if path.read_bytes() != expected:
        raise ValueError(f"runner has changed since {BASELINE}: {source}")
    env = os.environ | LOCALE
    if offline:
        env["PATH"] = "/llmlang-fixture-no-tools"
    run = subprocess.run([PYTHON, "-B", path, *arguments], cwd=ROOT, env=env,
                         capture_output=True, check=True, timeout=180)
    if not file:
        output.write_bytes(run.stdout)
    current = output.read_bytes()
    prior = archived.read_bytes()
    data, reference = json.loads(current), json.loads(prior)
    return data, reference, {
        "source": source, "source_sha256": sha256(expected).hexdigest(),
        "archive": archived.relative_to(ROOT).as_posix(), "archive_sha256": sha256(prior).hexdigest(),
        "output": output.name, "output_sha256": sha256(current).hexdigest(),
        "byte_equal": prior == current, "stderr": run.stderr.decode(), "exit_code": run.returncode,
        "top_level_delta": sorted(key for key in data.keys() | reference.keys()
                                  if data.get(key) != reference.get(key)),
    }


def schedules(ledger):
    groups = {}
    for row in ledger["cases"]:
        groups.setdefault(row["policy"], []).append(row)
    evidence = {}
    for policy, rows in groups.items():
        first = rows[0]["schedule"]
        reader = tuple(op for op in first if op.startswith(("pin:", "read:")))
        writer = tuple(op for op in first if op not in reader)
        routes = set()
        # Binary words of the right multiplicity yield all linear extensions
        # of the two ordered lists. This ignores the harness combinations().
        for word in product((0, 1), repeat=len(first)):
            if sum(word) != len(writer):
                continue
            readers, writers = iter(reader), iter(writer)
            routes.add(tuple(next(writers) if bit else next(readers) for bit in word))
        seen = {tuple(row["schedule"]) for row in rows}
        if routes != seen or len(seen) != len(rows):
            raise ValueError(f"schedule coverage differs for {policy}")
        observed = Counter(row["outcome"] for row in rows)
        observed["retirement_deferred"] = sum(row["retirement_deferred"] for row in rows)
        if observed != Counter(ledger["counts"][policy]):
            raise ValueError(f"published counts differ for {policy}")
        evidence[policy] = len(routes)
    return evidence


def checked_replays(args):
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    lean, opt = args.lean.resolve(), args.opt.resolve()
    rt13 = "research/compiler-and-translation/RT-13/LLVM-CHECKED-ADD-LEAN-01"
    rt32 = "research/formal-verification/RT-32/LEAN-ARTIFACT-REPLAY-01"
    sqlite_git = "research/toolchain-and-collaboration/RT-19/sqlite-git-crash-recovery"
    generations = "research/toolchain-and-collaboration/RT-19/GENERATION-PUBLICATION-01"
    records = {}
    for name, source, options in (
        ("rt13", rt13, ["--lean", lean, "--opt", opt]),
        ("rt32", rt32, ["--lean", lean, "--output", out / "rt32.json"]),
        ("rt19-generations", generations, [out / "rt19-generations.json"]),
        ("rt19-sqlite", sqlite_git, ["--output", out / "rt19-sqlite.json"]),
    ):
        data, old, receipt = replay(
            f"{source}/run.py", options, ROOT / source / ("results.json" if name == "rt19-sqlite" else "evidence.json"),
            out / f"{name}.json", file=name != "rt13", offline=name == "rt13",
        )
        if name == "rt19-sqlite":
            fields = ("cases", "controls")
            receipt["outcome_sections_equal"] = {field: data[field] == old[field] for field in fields}
            receipt["changed_prototype_inputs"] = {
                path: [old["prototype_input_sha256"].get(path), data["prototype_input_sha256"].get(path)]
                for path in sorted(old["prototype_input_sha256"].keys() | data["prototype_input_sha256"].keys())
                if old["prototype_input_sha256"].get(path) != data["prototype_input_sha256"].get(path)
            }
        else:
            if not receipt["byte_equal"]:
                raise ValueError(f"{name} differs from the archive")
            if name == "rt19-generations":
                receipt["independent_schedule_counts"] = schedules(data)
        records[name] = receipt
    result = {
        "baseline": BASELINE, "platform": platform.platform(), "python": platform.python_version(),
        "sqlite": sqlite3.sqlite_version, "git": subprocess.check_output(["git", "--version"], text=True).strip(),
        "tools": {name: {"version": subprocess.check_output([tool, "--version"], text=True).splitlines()[0],
                         "sha256": sha256(tool.read_bytes()).hexdigest()}
                  for name, tool in (("lean", lean), ("opt", opt))},
        "environment": LOCALE, "per_fixture_timeout_seconds": 180, "replays": records,
    }
    (out / "replays.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    if not all(records["rt19-sqlite"]["outcome_sections_equal"].values()):
        raise SystemExit(1)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("output", "lean", "opt"):
        parser.add_argument(f"--{option}", required=True, type=Path)
    checked_replays(parser.parse_args())
