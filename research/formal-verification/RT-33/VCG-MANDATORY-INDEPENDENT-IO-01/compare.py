"""Compare exact replay receipts while retaining fresh identity observations."""

from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def summarize(data):
    """Retain every stable field and record only the identified per-run variants."""
    run = json.loads(data)
    observation = run["observations"]
    created = observation["publication"].pop("snapshot_id")
    imported = observation["reimport"].pop("snapshot_id")
    require(created == imported, "reimport and published snapshots differ")
    builtin = observation["resolved_input_snapshots"]["builtin"].pop("snapshot_id")
    variable = {"published_and_reimported_snapshot_id": created, "builtin_snapshot_id": builtin,
                "raw_receipt_sha256": sha256(data).hexdigest(), "elf_sha256": {},
                "maximum_sampled_scratch_bytes": run.pop("maximum_sampled_scratch_bytes")}
    for label, build in run["optimizations"].items():
        require(build["request"].pop("snapshot_id") == created, "build snapshot differs")
        variable["elf_sha256"][label] = build["elf"].pop("elf_sha256")
    return run, variable


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("left", type=Path)
    parser.add_argument("right", type=Path)
    args = parser.parse_args()
    left, left_variable = summarize(args.left.read_bytes())
    right, right_variable = summarize(args.right.read_bytes())
    require(left == right, "a stable fixture, trust or runtime observation differs")
    cases = [case for build in left["optimizations"].values() for case in build["cases"]]
    require(len(cases) == 8, "unexpected measured case count")
    proof = left["observations"]["verification"]
    print(json.dumps({
        "stable_observation_sha256": sha256(json.dumps(left, sort_keys=True).encode()).hexdigest(),
        "raw_run_variants": {"37": left_variable, "91": right_variable},
        "launches_per_run": len(cases), "launches_across_runs": 2 * len(cases),
        "status_counts_per_run": {str(code): sum(case["exit"] == code for case in cases)
                                  for code in sorted({case["exit"] for case in cases})},
        "verification_status": proof["status"],
        "assumed_primitives": sum(status == "ASSUMED" for status in proof["primitives"].values()),
        "assumed_syscalls": sum(row["status"] == "ASSUMED" for row in proof["syscalls"].values()),
        "stable_text_sha256": {name: opt["elf"]["text_sha256"]
                               for name, opt in left["optimizations"].items()},
        "retained_managed_job_count": len(left["route"]["managed_cohort"]),
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
