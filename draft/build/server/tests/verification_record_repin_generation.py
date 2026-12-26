"""Measure callback repins including work outside journalled operations."""
import argparse
import os
from pathlib import Path
from unittest.mock import patch

from unified_duplicates_e2e import session
from unified_record_callback_repin_e2e import record_case
from verification_same_store import lines


def run(binary, root, store):
    root.mkdir(parents=True)
    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(root / "timing"),
                    LLMLANG_CI_CACHE_JOURNAL=str(root / "ci"), LLMLANG_CI_CACHE_TRACE="1"):
        with session(binary, root / "state", store) as client:
            record_case(client, root / "state")


def compare(before, after, timing):
    # Each run uses its own state directory. Keep exact selected query,
    # context, outcome, toolchain and all non-generation counters.
    def proof(path):
        rows = lines(path)
        assert len(rows) == 9
        for row in rows:
            row["trace"].pop("workspace")
            row["cache_stats"].pop("generation")
            row["cache_stats"].pop("generation_disk")
        return rows

    assert proof(before) == proof(after)
    for step, expected in (("request record result", 28), ("derive record result", 3)):
        samples = [e["elapsed_ns"] for e in lines(timing) if e["step"] == step]
        print(step, len(samples), sum(samples), "ns")
        assert len(samples) == expected


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    root = args.root.resolve() / args.store
    run(args.baseline.resolve(), root / "baseline", args.store)
    run(args.candidate.resolve(), root / "candidate", args.store)
    compare(root / "baseline/ci", root / "candidate/ci", root / "candidate/timing")
