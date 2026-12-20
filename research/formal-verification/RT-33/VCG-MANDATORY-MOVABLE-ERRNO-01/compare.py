"""Separate persistent result identities from run-specific artifact digests."""

import argparse
from copy import deepcopy
import json
from pathlib import Path


def stable(receipt):
    """Keep ordinary control and exit dispositions as independent-run checks."""
    projected = deepcopy(receipt)
    for row in projected["cases"].values():
        row.pop("leaf_snapshot", None)
        for build in row["builds"].values():
            del build["elf_sha256"]
        for run in row["runs"].values():
            del run["observer_sha256"]
    return projected


def main():
    """Compare seeds, preserving all original artifact identities in the raw ledgers."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    first, second = (json.loads(path.read_bytes()) for path in (args.first, args.second))
    assert stable(first) == stable(second)
    print(json.dumps(stable(first), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
