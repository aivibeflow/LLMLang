#!/usr/bin/env python3
"""Check matched Dafny valid, defective and reduced-guidance sources."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
BASELINE_REVISION = "1e8a41d298b7e4a1d50a118007d559d8570b8b7e"
FAULTS = {
    "P01": ("Copy", "a[dst + i] := saved[i];", "a[dst + i + 1] := saved[i];"),
    "P02": ("Search", "lo := mid + 1;", "lo := mid;"),
    "P03": ("Sort", "a[head], a[best] := right, left;", "a[head], a[best] := right, right;"),
    "P04": ("Link", "b.prev := a;", ""),
    "P05": ("CountNodes", "var r := CountNodes(right);", "var r := CountNodes(left);"),
}
GUIDANCE = {
    "P01": (),
    "P02": ("assert forall j :: lo <= j <= mid ==> a[j] <= a[mid];",
            "assert forall j :: mid <= j < hi ==> a[mid] <= a[j];"),
    "P03": ("assert multiset(a[start..end]) == multiset(before[start..end]);",),
    "P04": (),
    "P05": (),
}
# Fixed source-level witnesses document how to interpret each intended failure.
WITNESSES = {
    "P01": {"input": {"a": [8, 1, 0], "src": 0, "dst": 1, "len": 1},
            "correct": [8, 8, 0], "fault": [8, 1, 8]},
    "P02": {"input": {"a": [1], "key": 2}, "initial_bounds": [0, 1],
            "correct_next_bounds": [1, 1], "fault_next_bounds": [0, 1]},
    "P03": {"input": {"a": [2, 1], "start": 0, "len": 2},
            "correct": [1, 2], "fault": [1, 1]},
    "P04": {"input": {"a.next": None, "b.prev": None},
            "correct": {"a.next": "b", "b.prev": "a"}, "fault": {"a.next": "b", "b.prev": None}},
    "P05": {"input": {"root": {"left": "Empty", "right": {"left": "Empty", "right": "Empty"}}},
            "correct": 2, "fault": 1},
}
TOTALS = re.compile(r"finished with (\d+) verified, (\d+) errors?")
OPTIONS = ("--cores", "1", "--verification-time-limit", "20")


def hash_file(path):
    return sha256(path.read_bytes()).hexdigest()


def tool_version(path):
    return subprocess.check_output([path, "--version"], text=True, timeout=15).strip()


def substitute(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new)


def verify(dafny, z3, scratch, source, symbol):
    path = scratch / "Cases.dfy"
    path.write_text(source)
    arguments = [dafny, "verify", *OPTIONS, "--solver-path", z3]
    if symbol:
        arguments.extend(("--filter-symbol", f"{symbol}."))
    result = subprocess.run([*arguments, path.name], cwd=scratch, capture_output=True, text=True, timeout=35)
    log = result.stdout + result.stderr
    counts = TOTALS.search(log)
    assert counts is not None, log
    verified, errors = map(int, counts.groups())
    assert result.returncode in (0, 4), log
    assert result.returncode != 0 or verified > 0, log
    return {"exit": result.returncode, "verified": verified, "errors": errors,
            "source_sha256": hash_file(path), "diagnostics": log.strip().splitlines()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dafny", type=lambda s: Path(s).resolve())
    args = parser.parse_args()
    dafny = args.dafny
    source = (HERE / "Cases.dfy").read_text()
    tools = []
    observations = []
    for version in ("4.12.1", "4.14.1"):
        z3 = dafny.parent / "z3" / "bin" / f"z3-{version}"
        tools.append({"version": tool_version(z3), "sha256": hash_file(z3)})
        with TemporaryDirectory(prefix="llmlang-dafny-acceptance-") as tmp:
            scratch = Path(tmp)
            full = verify(dafny, z3, scratch, source, None)
            assert full["exit"] == 0 and full["verified"] >= 13, full
            observations.append({"solver": version, "case": "all", "variant": "reference", **full})
            for case, (symbol, old, new) in FAULTS.items():
                valid = verify(dafny, z3, scratch, source, symbol)
                fault = verify(dafny, z3, scratch, substitute(source, old, new), symbol)
                assert valid["exit"] == 0, valid
                assert fault["exit"] == 4 and fault["errors"] > 0, (case, fault)
                observations.append({"solver": version, "case": case, "variant": "reference", **valid})
                observations.append({"solver": version, "case": case, "variant": "fault", **fault})
                if GUIDANCE[case]:
                    reduced = source
                    for line in GUIDANCE[case]:
                        reduced = substitute(reduced, line, "")
                    result = verify(dafny, z3, scratch, reduced, symbol)
                    observations.append({"solver": version, "case": case, "variant": "reduced-guidance", **result})
    assemblies = ("Dafny.dll", "DafnyCore.dll", "Boogie.Core.dll", "Boogie.ExecutionEngine.dll")
    print(json.dumps({
        "schema": "llmlang-dafny-acceptance/1", "baseline": BASELINE_REVISION,
        "python": platform.python_version(), "machine": platform.machine(), "system": platform.system(),
        "sources": {name: hash_file(HERE / name) for name in ("Cases.dfy", "run.py")},
        "dafny": {"version": tool_version(dafny), "sha256": hash_file(dafny),
                  "assemblies": {name: hash_file(dafny.parent / name) for name in assemblies}},
        "solvers": tools, "options": OPTIONS, "manual_source_witnesses": WITNESSES,
        "fault_definitions": FAULTS, "removed_guidance": GUIDANCE, "observations": observations,
    }, indent=2))


if __name__ == "__main__":
    main()
