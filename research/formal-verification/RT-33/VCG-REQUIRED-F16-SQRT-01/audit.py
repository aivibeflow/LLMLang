"""Independently check all half square roots by exact squared midpoints."""

import argparse
from bisect import bisect_left
from collections import Counter
from gzip import decompress
import hashlib
import json
from pathlib import Path
import struct
import subprocess


MAX_FINITE = 0x7bff


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def ticks(word):
    """Each positive half value is an integer multiple of 2^-24."""
    e, f = (word >> 10) & 31, word & 1023
    return ((1024 + f) << (e - 1)) if e else f


def rounded(word, squares):
    """Compare sqrt(input) to output midpoints without a floating operation."""
    if word in (0, 0x8000, 0x7c00):
        return word, False
    if word > 0x7c00:
        return 0x7e00, False
    target = ticks(word) << 24
    upper = bisect_left(squares, target)
    if squares[upper] == target:
        return upper, False
    lower = upper - 1
    midpoint = (ticks(lower) + ticks(upper))**2
    distance = 4 * target - midpoint
    if distance == 0:
        return (lower if lower % 2 == 0 else upper), True
    return (upper if distance > 0 else lower), False


def numeric_observation(rows, data):
    squares = [ticks(word)**2 for word in range(MAX_FINITE + 1)]
    values = [rounded(word, squares) for word in range(65536)]
    checked = []
    for row in rows:
        raw = decompress((data / row["output_archive"]).read_bytes())
        assert sha(raw) == row["output_sha256"] and len(raw) == 65536 * 2
        for word, ((actual,), (expected, _)) in enumerate(zip(struct.iter_unpack("<H", raw), values, strict=True)):
            assert actual == expected, (word, actual, expected)
        checked.append({"optimization": row["optimization"], "outputs": len(values), "sha256": sha(raw)})
    assert len(checked) == 2 and checked[0]["sha256"] == checked[1]["sha256"]
    return checked, values


def replay(network, z3):
    queries = network["wires"]
    joined = "".join(row["normalized_wire"] for row in queries)
    result = subprocess.run([z3, "-in", "-smt2"], input=joined, capture_output=True, text=True, timeout=180, check=True)
    lines = result.stdout.splitlines()
    assert not result.stderr and len(lines) == len(queries) and set(lines) <= {"sat", "unsat"}
    assert all(sha(row["normalized_wire"].encode()) == row["sha256"] and row["count"] > 0 for row in queries)
    return {row["sha256"]: verdict for row, verdict in zip(queries, lines, strict=True)}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("raw", "z3", "data"):
        cli.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    args = cli.parse_args()
    raw = args.raw.read_bytes()
    capture = json.loads(raw)
    assert sha(args.z3.read_bytes()) == capture["pins"]["z3"]
    assert not set(capture["absent"]).intersection(capture["exec_attempt_basenames"])
    ordinary = capture["observed"]
    checked, values = numeric_observation(ordinary["native"], args.data)
    verdicts = replay(ordinary, args.z3)
    calls = ordinary["calls"]
    retired = [row for row in calls if row.get("label") == "f16-sqrt-retired"]
    assert len(retired) == 1 and retired[0]["error"] == "ValidationFailed"
    preview, = [row for row in calls if row["method"] == "verify_workspace"]
    assert {row["obligation"]["kind"] for row in preview["runs"]} == {"body_conformance", "public_refinement"}
    assert all(row["certificate"] is None and row["status"] == "VERIFIED" for row in preview["runs"])
    successful, failure = [row for row in calls if row["method"] == "commit_workspace"]
    assert successful["publication"] and failure["error"] == "VerificationFailed" and not failure["publication"]
    observed = {}
    for row in failure["verification"]["failures"]:
        example = row["evidence"]["counterexample"]
        number = int(example["value"]["bits"], 16)
        observed[f"{number:#06x}"] = {"reason": row["kind"], "oracle": f"{values[number][0]:#06x}",
                                       "actual": example.get("result", {}).get("bits")}
    assert observed["0x0000"]["reason"] == "word-definedness" and observed["0x0000"]["actual"] is None
    assert observed["0x8000"] == {"reason": "body-postcondition", "oracle": "0x8000", "actual": "0x0000"}
    assert observed["0x2bff"]["reason"] == "body-postcondition"
    assert int(observed["0x2bff"]["actual"], 16) == values[0x2bff][0] + 1
    phases = []
    for row in [preview, successful, failure]:
        phases.append(dict(Counter(verdicts[wire["sha256"]] for wire in row["wires"] for _ in range(wire["count"]))))
    print(json.dumps({"raw_sha256": sha(raw), "audit_sha256": sha(Path(__file__).read_bytes()),
                      "native": checked, "signed_rounding_controls": observed, "phase_verdict_counts": phases,
                      "distinct_replayed_wires": dict(Counter(verdicts.values())),
                      "half_midpoint_ties": sum(tie for _, tie in values)}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
