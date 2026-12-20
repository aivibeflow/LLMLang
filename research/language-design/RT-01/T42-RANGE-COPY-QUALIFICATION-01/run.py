"""Replay the Lean source model and compare a bounded independent snapshot oracle."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import subprocess

HERE = Path(__file__).resolve().parent
BASELINE = "cd373a24920d0684d78089c946cf4196a10f8261"
ADDRESSES = (*range(8), *range(32, 40))


def independent(pattern, src, dst, count, shift):
    """Compute the full final memory from slices and list exact addresses."""
    memory = {location: (location * 17 + 13) % 256 if pattern else 0 for location in ADDRESSES}
    region = [memory[src + step] for step in range(count)]
    memory.update(zip(range(32 + dst + shift, 32 + dst + shift + count), region, strict=True))
    events = [event for step in range(count) for event in
              (("read", src + step), ("write", 32 + dst + shift + step))]
    return [memory[address] for address in ADDRESSES], [list(event) for event in events]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda p: Path(p).resolve())
    options = parser.parse_args()
    source = HERE / "Copy.lean"
    results = subprocess.check_output([options.lean, "--run", source], text=True, timeout=30).splitlines()
    axioms = [line for line in results if line.startswith("'")]
    assert len(axioms) == 6 and all("sorryAx" not in line for line in axioms), axioms
    observations = [json.loads(line) for line in results if line.startswith("[")]
    expected_keys = list(product(range(2), range(3), range(3), range(5), range(2)))
    assert len(observations) == len(expected_keys)
    found, differing, invalid, hidden = 0, 0, 0, 0
    for key, row in zip(expected_keys, observations, strict=True):
        pattern, src, dst, count, shift = key
        assert tuple(row[:5]) == key
        memory, events = independent(*key)
        assert (row[5], row[6]) == (memory, events)
        correct, _ = independent(pattern, src, dst, count, 0)
        admissible = all(src <= address < src + count if kind == "read" else
                         32 + dst <= address < 32 + dst + count for kind, address in events)
        assert admissible == (shift == 0 or count == 0)
        found += not shift
        if shift:
            differing += memory != correct
            invalid += not admissible
            hidden += memory == correct and not admissible
    print(json.dumps({
        "schema": "llmlang-t42-range-copy-source-model/1", "baseline": BASELINE,
        "python": platform.python_version(), "machine": platform.machine(),
        "lean": subprocess.check_output([options.lean, "--version"], text=True).strip(),
        "lean_sha256": sha256(options.lean.read_bytes()).hexdigest(),
        "sources": {p.name: sha256(p.read_bytes()).hexdigest() for p in (source, Path(__file__))},
        "axioms": axioms, "correct_profile_cases": found, "shift_value_mismatches": differing,
        "shift_access_failures": invalid, "shift_access_failures_with_equal_memory": hidden,
        "observations": observations,
    }, indent=2))


if __name__ == "__main__":
    main()
