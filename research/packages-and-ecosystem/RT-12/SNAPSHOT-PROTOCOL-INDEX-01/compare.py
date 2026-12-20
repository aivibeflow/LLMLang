"""Check identical query batches, response counts and bytes across timing runs."""

import argparse
import json
from pathlib import Path


def stable(receipt):
    """Preserve exact workload and resource counters apart from measured peaks and times."""
    for group in receipt["cohorts"]:
        for row in group["samples"]:
            del row["wall_ns"]
        for row in group["allocations"]:
            del row["python_peak_bytes"]
    return receipt


def main():
    """Fail on any structural, workload or application-I/O difference."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    assert stable(json.loads(args.first.read_bytes())) == stable(json.loads(args.second.read_bytes()))


if __name__ == "__main__":
    main()
