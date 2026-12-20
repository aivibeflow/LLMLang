"""Reconcile stable observations and project process traces without arguments."""

import argparse
from collections import Counter
from copy import deepcopy
import json
from pathlib import Path
import re


MODES = ("restricted", "managed")
FORBIDDEN = {"boogie", "dotnet", "java", "javac", "why3", "z3"}
EXEC = re.compile(r'execve\("([^"]+)"')


def stable(raw):
    """Keep profile behavior and exact executable sections, excluding fresh identities."""
    result = deepcopy(raw)
    fresh = {}
    for mode in MODES:
        profile = result["observations"][mode]
        snapshot = profile.pop("snapshot")
        assert len(snapshot) == 64
        fresh[mode] = {"snapshot": snapshot, "elf_sha256": {
            name: run["elf"].pop("elf_sha256") for name, run in profile["profiles"].items()
        }}
    return result, fresh


def trace_projection(trace, fresh):
    """Bind each execve attempt to its isolated server run and count executable names."""
    attempts = {mode: Counter() for mode in MODES}
    mode = None
    started = []
    for line in trace.read_text().splitlines():
        match = EXEC.search(line)
        if match is None:
            continue
        name = Path(match.group(1)).name
        if name == "llmlang-server":
            matches = [choice for choice in MODES if f"llmlang-io-{choice}-" in line]
            assert len(matches) == 1
            mode, = matches
            started.append(mode)
        if mode is None:
            continue
        snapshot = fresh[mode]["snapshot"]
        if name == f"{snapshot}-linux-x86_64":
            name = "fixture O0"
        elif name == f"{snapshot}-linux-x86_64-opt":
            name = "fixture O3"
        attempts[mode][name] += 1
    assert started == list(MODES)
    for counts in attempts.values():
        assert counts["rustc"] == 2
        assert counts["fixture O0"] == counts["fixture O3"] == 4
        assert not (set(counts) & FORBIDDEN)
    return attempts


def main():
    """Compare two regular runs and the supplementary execve observation."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path, nargs=3)
    parser.add_argument("execve_trace", type=Path)
    args = parser.parse_args()
    results = [stable(json.loads(path.read_text())) for path in args.raw]
    first, first_ids = results[0]
    assert all(first == observed for observed, _ in results[1:])
    restricted, managed = (first["observations"][mode] for mode in MODES)
    assert restricted["verification"] == managed["verification"]
    assert restricted["authored_impl"] == managed["authored_impl"]
    for level in ("O0", "O3"):
        left, right = (result["profiles"][level] for result in (restricted, managed))
        assert left["cases"] == right["cases"]
        text_matches = left["elf"]["text_sha256"] == right["elf"]["text_sha256"]
        assert text_matches == (level == "O3")
    print(json.dumps({"observations": first, "fresh_identities": [
        first_ids, results[1][1], results[2][1]
    ], "execve_attempts": trace_projection(args.execve_trace, results[2][1])},
        sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
