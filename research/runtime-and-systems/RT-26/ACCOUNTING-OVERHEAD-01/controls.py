#!/usr/bin/env python3
"""Replay independent RT-26 controls on the current host."""

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys

from run import HERE, sha


CONTROL_FIXTURES = {
    "migration": "MIGRATING-CPU-01",
    "cancellation": "LINUX-IO-CANCEL-01",
    "socket": "LINUX-SOCKET-BUDGET-01",
}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    env = {**os.environ, "LC_ALL": "C", "PYTHONHASHSEED": "37"}
    records = {}
    for identifier, fixture in CONTROL_FIXTURES.items():
        path = HERE.parent / fixture
        output = args.output / f"{identifier}.json"
        command = [sys.executable, "-B", path / "run.py", "--output", output]
        if identifier == "migration":
            command.extend(["--sample", args.output / "migration-sample.json"])
        subprocess.run(command, env=env, check=True, timeout=90)
        reference = path / "evidence.json"
        if output.read_bytes() != reference.read_bytes():
            raise ValueError(f"Control {identifier} differs from its retained reference")
        records[identifier] = {"outcome": "byte_equal", "fixture": fixture,
                               "evidence_sha256": sha(output), "runner_sha256": sha(path / "run.py")}
    records["migration"]["timing_sample_sha256"] = sha(args.output / "migration-sample.json")
    (args.output / "manifest.json").write_text(json.dumps(records, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
