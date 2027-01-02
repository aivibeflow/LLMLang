"""Falsify replay invariants independently of a solver installation."""
import copy
import gzip
import json
from pathlib import Path
import sys

from check import check


def rejects(source, stage, change):
    altered = copy.deepcopy(source)
    row, = [r for r in altered["records"] if r["stage"] == stage]
    change(row)
    try:
        check(altered)
    except AssertionError:
        return
    raise AssertionError("accepted mutation in "+stage)


if __name__ == "__main__":
    data = json.loads(gzip.decompress(Path(sys.argv[1]).read_bytes()))
    for run in data.values():
        check(run)
        rejects(run, "consumer.first", lambda r:r["closure"].pop())
        rejects(run, "consumer.again", lambda r:r["cache"]["generation"].update(misses=1))
        rejects(run, "repin.first", lambda r:r["selection"].clear())
        rejects(run, "changed.first", lambda r:r["cache"]["verdicts"].update(misses=0))
        rejects(run, "clean0.first", lambda r:r.update(source="stale"))
        rejects(run, "clean1.again", lambda r:r["cache"]["certificates"].update(replayed=1))
        rejects(run, "clean0.commit", lambda r:r.update(version="stale"))
    print(f"{7*len(data)} altered projections refused")
