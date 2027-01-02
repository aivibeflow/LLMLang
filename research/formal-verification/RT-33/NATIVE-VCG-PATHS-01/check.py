"""Kernel-check path completeness and compare the admitted scalar sample with plain arithmetic."""

import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "4f83e3a12765b2a447a19cb5a075a690836ecb01"
LOW, HIGH = -(1 << 63), (1 << 63) - 1
THEOREMS = (
    "exact_paths", "obligation_exact", "reachable_exact", "dropped_overflow_hidden_on_success",
    "dropped_overflow_at_maximum", "assertion_is_observable", "empty_domain_makes_the_postcondition_vacuous",
    "lowered_pair_cannot_erase_the_first_check", "post_assignment_assertion_preserves_prior_write",
)
PROGRAMS = {"increment": 2, "bounded": 3, "assertion": 3, "excluded": 2, "pair": 3, "post-assertion": 3}


def oracle(program, value, before):
    """Give the finite reference observation directly as mathematical case distinctions."""
    if program == "excluded":
        return "excluded", 0, 0
    if program == "assertion" and value <= 0:
        return "assertion-failed", 0, before
    if value == HIGH:
        if program == "bounded":
            return "returned", HIGH, before
        return "overflow", 0, before
    if program == "pair":
        return "returned", value, value
    if program == "post-assertion" and value != -1:
        return "assertion-failed", 0, value + 1
    return "returned", value + 1, value + 1


def check_axioms(lines):
    """Reject missing statements and admitted or unexpected Lean axioms."""
    axioms = {}
    for expected, line in zip(THEOREMS, lines, strict=True):
        header, _, value = line.partition(" depends on axioms: ")
        if value:
            assert value.startswith("[") and value.endswith("]")
            used = value[1:-1].split(", ")
        else:
            header = line.removesuffix(" does not depend on any axioms")
            assert header != line
            used = []
        assert header == f"'NativeVCGPaths.{expected}'" and set(used) <= {"propext", "Quot.sound"}
        axioms[expected] = used
    return axioms


def main():
    """Replay exact theorem checks and preserve all measured finite observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    version = subprocess.check_output([str(args.lean), "--version"], text=True).strip()
    assert re.search(r"version 4\.36\.0,", version), version
    path = HERE / "Paths.lean"
    command = [str(args.lean), "-DwarningAsError=true", "--run", str(path)]
    output = subprocess.run(command, capture_output=True, text=True, check=True, timeout=40)
    assert not output.stderr
    lines = output.stdout.splitlines()
    axioms = check_axioms(lines[:len(THEOREMS)])
    observed, outcomes = [], Counter()
    values = (LOW, LOW + 1, -9, -1, 0, 1, 9, HIGH - 1, HIGH)
    cells = (LOW, 0, 17, HIGH)
    combinations = product(PROGRAMS, values, cells)
    for expected, row in zip(combinations, lines[len(THEOREMS):], strict=True):
        program, value, initial_cell, paths, selected, tag, returned, final_cell = row.split(",")
        value, initial_cell = int(value), int(initial_cell)
        assert (program, value, initial_cell) == expected
        assert int(paths) == PROGRAMS[program]
        assert int(selected) == (tag != "excluded")
        assert (tag, int(returned), int(final_cell)) == oracle(program, value, initial_cell)
        outcomes[tag] += 1
        observed.append(row)
    pinned = subprocess.check_output(
        ["git", "show", f"{PIN}:research/formal-verification/RT-33/NATIVE-VCG-BASELINE-01/evidence.json"], cwd=ROOT,
    )
    print(json.dumps({
        "baseline_revision": PIN, "baseline_receipt_sha256": sha256(pinned).hexdigest(),
        "model_sha256": sha256(path.read_bytes()).hexdigest(), "lean_sha256": sha256(args.lean.read_bytes()).hexdigest(),
        "lean_version": version, "python": platform.python_version(), "axioms": axioms,
        "fixed_initial_inputs": values, "fixed_initial_cells": cells, "program_path_counts": PROGRAMS,
        "sample_outcome_counts": outcomes, "csv_columns": (
            "program,value,initial_cell,generated_paths,selected_paths,outcome,returned_value,final_cell"
        ), "sample_csv_rows": observed,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
