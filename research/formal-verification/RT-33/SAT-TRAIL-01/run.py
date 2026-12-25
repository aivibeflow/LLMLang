"""Produce ordered attempts on the prospective roster."""
import copy
import hashlib
import itertools
import json
from pathlib import Path

from search import Session, solve, split

PIN = "4e513905ac6feac1f620a3fb8eff31689f23bc91"


def inputs():
    full = list(itertools.product((-1, 1), (-2, 2), (-3, 3)))
    for mask in range(256):
        yield 3, [list(c) for i, c in enumerate(full) if mask & (1 << i)]
    raw = Path("../LRAT-CHECKER-BASELINE-01/evidence.json").read_bytes()
    assert hashlib.sha256(raw).hexdigest() == "06603e0dab14c816f401df303a402cf95200c1f3b1c01f98e28871470aa23577"
    for name in ("unit", "four", "sat", "swapped"):
        lines = json.loads(raw)["positive_inputs"][name]["cnf"].splitlines()[1:]
        yield 4, [[1] + [x + 2 if x > 0 else x - 2 for x in map(int, line.split()[:-1])]
                  for line in lines]
    for db in ([[1, 3, 4], [1, 3, -4]], [[1, 4], [1, -4]], [], [[]]):
        yield 4, db
    yield 4, [[-1, 2, 3], [-1, 2, -3], [1, -2, 3], [1, -2, -3]]


def collect():
    for index, (n, base) in enumerate(inputs()):
        session = Session(n, base)
        queries = [0, 0, 0, 1, 0, 0, 0, 0, -1, 0]
        if index == 264:
            queries.extend([1, -1, 0, 0, -1, 0])
        for step, assumption in enumerate(queries):
            if step == 13:
                session.push(1)
            if step in (2, 5):
                session.push(-1 if step == 2 else 2)
            if step in (6, 7, 14):
                session.pop()
            active, saved = copy.deepcopy(session.frames[-1])
            db = active + ([[assumption]] if assumption else [])
            reference = copy.deepcopy(session)
            warm = reference.query(assumption)
            attempts = []
            snapshot = copy.deepcopy(session.frames)
            for limit in range(len(warm[1])):
                stopped = session.query(assumption, limit)
                assert session.frames == snapshot
                retry = copy.deepcopy(session).query(assumption)
                attempts.append([stopped, retry])
            threshold = session.query(assumption, len(warm[1]))
            assert session.frames == reference.frames
            yield [PIN, index, step, n, db, saved, split(n, db), solve(n, db, []),
                   warm, attempts, threshold, session.frames[-1][1]]


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    for row in collect():
        print(json.dumps(row, separators=(",", ":")))
