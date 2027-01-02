"""Compare provider outcomes while keeping exact publication identities for each run."""

from hashlib import sha256
import json
from pathlib import Path
import sys


def summarize(path):
    """Check same-run snapshot references before comparing stable facts across replays."""
    raw = Path(path).read_bytes()
    run = json.loads(raw)
    snapshots = run.pop("published_snapshots")
    assert len(snapshots) == len(set(snapshots)) == 3
    for entry, expected in zip(run["native"], (snapshots[0], snapshots[2]), strict=True):
        assert entry.pop("snapshot_id") == expected
    return run, {"receipt_sha256": sha256(raw).hexdigest(), "published_snapshots": snapshots}


def main(first, second):
    """Archive per-run identities without hiding native artifact or verdict differences."""
    a, first_ids = summarize(first)
    b, second_ids = summarize(second)
    assert a == b
    print(json.dumps(a | {"raw_run_variants": [first_ids, second_ids]}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main(*sys.argv[1:])
