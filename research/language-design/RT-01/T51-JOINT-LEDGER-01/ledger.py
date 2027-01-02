"""Replay model edges through SQL transactions and the exact native decision."""

from dataclasses import replace
from pathlib import Path
import sqlite3

from model import CLIENTS, EMPTY, select
from native import unpack

SCHEMA = """
CREATE TABLE current (
  id INTEGER PRIMARY KEY CHECK(id=1),
  a INTEGER NOT NULL CHECK(a BETWEEN 0 AND 5),
  b INTEGER NOT NULL CHECK(b BETWEEN 0 AND 5),
  rev INTEGER NOT NULL CHECK(rev BETWEEN 0 AND 2)
);
CREATE TABLE receipts (
  client TEXT NOT NULL UNIQUE CHECK(client IN ('X','Y')),
  status TEXT NOT NULL CHECK(status IN ('Posted','Insufficient','Full')),
  a INTEGER NOT NULL CHECK(a BETWEEN 0 AND 5),
  b INTEGER NOT NULL CHECK(b BETWEEN 0 AND 5),
  rev INTEGER PRIMARY KEY CHECK(rev BETWEEN 1 AND 2)
);"""


def contents(db):
    """Read one current record and the durable receipt prefix in revision order."""
    balances = db.execute("SELECT a,b,rev FROM current").fetchone()
    history = tuple(db.execute("SELECT client,status,a,b,rev FROM receipts ORDER BY rev"))
    return balances, history


def reset(db, state):
    """Restore an exact predecessor in the isolate before replaying one edge."""
    db.execute("BEGIN")
    db.execute("DELETE FROM receipts")
    db.execute("DELETE FROM current")
    db.execute("INSERT INTO current VALUES (1,?,?,?)", (state.a, state.b, state.rev))
    db.executemany("INSERT INTO receipts VALUES (?,?,?,?,?)", state.ledger)
    db.execute("COMMIT")


def concrete(db, state, i, decide, allow_stale=False, before_commit=None):
    """Execute one read or publish using real transactions and the native scalar body."""
    if state.phase[i] == "pending":
        db.execute("BEGIN")
        saved, receipts = contents(db)
        db.execute("COMMIT")
        assert saved == (state.a, state.b, state.rev) and receipts == state.ledger
        return replace(state, saved=select(state.saved, i, saved), phase=select(state.phase, i, "ready"))
    assert state.phase[i] == "ready"
    db.execute("BEGIN IMMEDIATE")
    latest, _ = contents(db)
    saved = state.saved[i]
    after_saved = select(state.saved, i, EMPTY)
    if saved[2] != latest[2] and not allow_stale:
        db.execute("ROLLBACK")
        assert contents(db) == (latest, state.ledger)
        return replace(state, saved=after_saved, phase=select(state.phase, i, "pending"))
    status, a, b = unpack(decide(saved[0], saved[1], state.commands[i]))
    prior_revision = latest[2]
    revision = prior_revision + 1
    result = db.execute("UPDATE current SET a=?,b=?,rev=? WHERE rev=?",
                        (a, b, revision, prior_revision))
    assert result.rowcount == 1
    db.execute("INSERT INTO receipts VALUES (?,?,?,?,?)", (CLIENTS[i], status, a, b, revision))
    if before_commit is not None:
        before_commit()
    db.execute("COMMIT")
    actual, rows = contents(db)
    assert rows[:-1] == state.ledger and actual == (a, b, revision)
    return replace(state, a=a, b=b, rev=revision, saved=after_saved,
                   phase=select(state.phase, i, "done"), ledger=rows)


def make(path=":memory:"):
    """Create a fresh SQLite ledger in its own scope."""
    db = sqlite3.connect(path, isolation_level=None)
    db.executescript(SCHEMA)
    return db


def reader_visibility(path: Path, state, client, decide):
    """Check separate WAL reader snapshots across the one atomic writer commit."""
    writer = make(path)
    observer = None
    try:
        assert writer.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        reset(writer, state)
        observer = sqlite3.connect(path, isolation_level=None)
        observer.execute("BEGIN")
        before = contents(observer)

        def precommit():
            assert contents(observer) == before

        after = concrete(writer, state, client, decide, before_commit=precommit)
        assert contents(observer) == before
        observer.execute("COMMIT")
        exposed = contents(observer)
        assert exposed == ((after.a, after.b, after.rev), after.ledger)
        return {"prior": before, "after": exposed}
    finally:
        if observer is not None:
            observer.close()
        writer.close()
