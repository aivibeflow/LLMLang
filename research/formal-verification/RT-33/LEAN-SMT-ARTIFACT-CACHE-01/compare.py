"""Separate timing variation from reproducible cache-admission evidence."""

from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path


def read(path):
    """Remove only the declared sampled time and retained-size fields."""
    data = path.read_bytes()
    record = json.loads(data)
    timed = {"commit": record["smt"].pop("commit_elapsed_ns"),
             "lean_build": record["lean"].pop("cold_build_ns")}
    for name, row in record["smt"]["phases"].items():
        timed[f"smt/{name}/rpc"] = row.pop("elapsed_ns")
        for index, call in enumerate(row["checker_calls"]):
            timed[f"smt/{name}/carcara/{index}"] = call.pop("elapsed_ns")
    for name, row in record["lean"]["cold"].items():
        for field in ("export_ns", "check_ns"):
            timed[f"lean/{name}/{field}"] = row.pop(field)
    for name, row in record["lean"]["reuse"].items():
        for field in ("lookup_ns", "check_elapsed_ns"):
            if field in row:
                timed[f"lean/{name}/{field}"] = row.pop(field)
    sampled_bytes = record.pop("sampled_scratch_bytes")
    return record, timed, {"raw_sha256": sha256(data).hexdigest(), "sampled_scratch_bytes": sampled_bytes}


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("left", type=Path)
    parser.add_argument("right", type=Path)
    args = parser.parse_args()
    left, left_timing, left_raw = read(args.left)
    right, right_timing, right_raw = read(args.right)
    if left != right or left_timing.keys() != right_timing.keys():
        raise ValueError("a stable evidence field or timing stage differs")
    canonical = json.dumps(left, separators=(",", ":"), sort_keys=True).encode()
    ranges = {stage: [min(left_timing[stage], right_timing[stage]),
                      max(left_timing[stage], right_timing[stage])] for stage in left_timing}
    print(json.dumps({
        "stable_evidence_sha256": sha256(canonical).hexdigest(),
        "smt_phase_count_per_trial": len(left["smt"]["phases"]),
        "lean_reuse_and_control_count_per_trial": len(left["lean"]["reuse"]),
        "observed_range_ns": ranges,
        "raw_observations": {"37": left_raw, "91": right_raw},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
