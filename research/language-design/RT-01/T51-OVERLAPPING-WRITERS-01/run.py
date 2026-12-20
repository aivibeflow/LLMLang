#!/usr/bin/env python3
"""Check T51 receipt linearization with overlapping SQLite write transactions."""

import argparse
from collections import Counter
from dataclasses import asdict
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import sqlite3
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = HERE.parent / "T51-JOINT-LEDGER-01"
ARCHIVE = BASE / "evidence.json"
sys.path.insert(0, str(BASE))
from ledger import contents, make, reset
from model import CLIENTS, MOVES, Snapshot, safe, transition
from native import build, shutdown_suite_daemons, unpack


def expected(state, client):
    """Compute the next model observation independently of SQLite."""
    _, result = transition(state, client)
    safe(result)
    return result


def persisted(state):
    """Project the reference state to persisted fields only."""
    return (state.a, state.b, state.rev), state.ledger


def read(db):
    """Read one actual transaction snapshot and release its read lock."""
    db.execute("BEGIN")
    state, _ = contents(db)
    db.execute("COMMIT")
    return state


def stage(db, saved, actor, command, decide, stale=False):
    """Stage an exact decision and receipt in the already held writer transaction."""
    current, _ = contents(db)
    if current[2] != saved[2] and not stale:
        return "Retry"
    result, a, b = unpack(decide(saved[0], saved[1], command))
    new_revision = current[2] + 1
    updated = db.execute("UPDATE current SET a=?,b=?,rev=? WHERE rev=?",
                         (a, b, new_revision, current[2]))
    assert updated.rowcount == 1
    db.execute("INSERT INTO receipts VALUES (?,?,?,?,?)",
               (CLIENTS[actor], result, a, b, new_revision))
    return result


def busy(db):
    """Prove the second connection is refused while another writer is holding the lock."""
    try:
        db.execute("BEGIN IMMEDIATE")
    except sqlite3.OperationalError as exc:
        assert exc.sqlite_errorcode == sqlite3.SQLITE_BUSY and not db.in_transaction, exc
    else:
        db.execute("ROLLBACK")
        raise AssertionError("second writer acquired an occupied lock")


def history(dbs, original, first, decide):
    """Exercise one real overlap followed by the stale retry and fresh publication."""
    second = 1 - first
    winner, contender, observer = dbs[first], dbs[second], dbs[2]
    reset(winner, original)
    saved_first, saved_second = read(winner), read(contender)
    ready = expected(expected(original, first), second)
    assert (saved_first, saved_second) == (ready.saved[first], ready.saved[second])
    observer.execute("BEGIN")
    assert contents(observer) == persisted(original)

    winner.execute("BEGIN IMMEDIATE")
    committed = expected(ready, first)
    assert stage(winner, saved_first, first, original.commands[first], decide) == committed.ledger[0][1]
    assert contents(winner) == persisted(committed)
    busy(contender)
    assert contents(observer) == persisted(original)
    winner.execute("COMMIT")
    assert contents(observer) == persisted(original)
    observer.execute("COMMIT")
    assert contents(observer) == persisted(committed)

    contender.execute("BEGIN IMMEDIATE")
    retries = expected(committed, second)
    assert stage(contender, saved_second, second, original.commands[second], decide) == "Retry"
    assert contents(contender) == persisted(retries)
    contender.execute("ROLLBACK")
    assert contents(observer) == persisted(retries)

    fresh = read(contender)
    assert fresh == persisted(committed)[0]
    finished = expected(expected(retries, second), second)
    contender.execute("BEGIN IMMEDIATE")
    assert stage(contender, fresh, second, original.commands[second], decide) == finished.ledger[-1][1]
    assert contents(observer) == persisted(committed)
    contender.execute("COMMIT")
    assert contents(observer) == persisted(finished)
    assert finished.ledger[0] == committed.ledger[0]
    assert finished.phase == ("done", "done")
    return finished.ledger


def stale_control(dbs, decide):
    """Permit an obsolete decision on purpose and check the reference rejects it."""
    a, b = dbs[:2]
    initial = Snapshot((0, 1), (1, -1), 0, 1, 0)
    reset(a, initial)
    saved_a, saved_b = read(a), read(b)
    b.execute("BEGIN IMMEDIATE")
    assert stage(b, saved_b, 1, -1, decide) == "Posted"
    b.execute("COMMIT")
    a.execute("BEGIN IMMEDIATE")
    assert stage(a, saved_a, 0, 1, decide, stale=True) == "Insufficient"
    a.execute("COMMIT")
    current, receipts = contents(a)
    modeled = expected(expected(initial, 0), 1)
    legal = expected(expected(modeled, 1), 0)
    assert current == (0, 1, 2) and persisted(legal) == ((1, 0, 1), (("Y", "Posted", 1, 0, 1),))
    assert receipts == (("Y", "Posted", 1, 0, 1), ("X", "Insufficient", 0, 1, 2))
    assert sum(current[:2]) == sum(initial.initial)
    return {"initial": asdict(initial), "stale_write": [current, receipts],
            "legal_stale_attempt": asdict(legal)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--observations", type=Path)
    args = parser.parse_args()
    counts = Counter()
    observed = []
    with TemporaryDirectory(prefix="llmlang-t51-overlap-") as directory:
        root = Path(directory)
        db_path = root / "ledger.sqlite"
        connections = [make(db_path)]
        try:
            assert connections[0].execute("PRAGMA journal_mode=WAL").fetchone() == ("wal",)
            connections.extend(sqlite3.connect(db_path, isolation_level=None, timeout=0)
                               for _ in range(2))
            for db in connections:
                db.execute("PRAGMA busy_timeout=0")
            decide, subject = build(args.server, root / "toolchain")
            for a, b, x, y, first in product(range(6), range(6), MOVES, MOVES, range(2)):
                original = Snapshot((a, b), (x, y), a, b, 0)
                receipts = history(connections, original, first, decide)
                counts[f"{receipts[0][1]} then {receipts[1][1]}"] += 1
                observed.append([a, b, x, y, CLIENTS[first], receipts])
            control = stale_control(connections, decide)
        finally:
            for db in connections:
                db.close()
            shutdown_suite_daemons()
    archived_subject = json.loads(ARCHIVE.read_bytes())["typed_subject"]
    assert {k: v for k, v in subject.items() if k != "elf_sha256"} == {
        k: v for k, v in archived_subject.items() if k != "elf_sha256"}
    subject.pop("elf_sha256")
    raw = json.dumps(observed, separators=(",", ":")).encode()
    if args.observations is not None:
        args.observations.write_bytes(gzip.compress(raw, mtime=0))
    paths = [Path(__file__), ARCHIVE, *(BASE / name for name in ("model.py", "ledger.py", "native.py",
                                                       "decision.body.json", "contract.json"))]
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "server_sha256": sha256(args.server.read_bytes()).hexdigest(),
                      "sources_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest()
                                         for path in paths},
                      "typed_subject": subject, "histories": len(observed),
                      "overlapping_writers_busy": len(observed), "stale_retries": len(observed),
                      "old_reader_views": len(observed), "outcomes": counts,
                      "observation_grid_sha256": sha256(raw).hexdigest(),
                      "stale_control": control}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
