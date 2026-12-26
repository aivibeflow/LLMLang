"""Exercise a paused single-generation policy migration in a local SQLite fixture."""

import json
from pathlib import Path
import sqlite3
import sys
import os

MIGRATION_EXIT = {"before_activate": 61, "after_activate": 62, "mixed_activation": 63}


def active_state(db):
    """Observe the single active generation and its physical order schema."""
    active, paused, admitted = db.execute("SELECT active,paused,admitted FROM service WHERE singleton=1").fetchone()
    tagged = "policy" in {row[1] for row in db.execute("PRAGMA table_info(orders)")}
    return {"active": active, "paused": bool(paused), "admitted": admitted, "has_policy_column": tagged,
            "consistent": tagged == (active == 2)}


def migrate(db, mode):
    """Add historical tags and activate one policy under a single transaction."""
    db.execute("BEGIN IMMEDIATE")
    start = active_state(db)
    assert start["consistent"]
    if start["active"] == 2:
        db.rollback()
        return "already-active"
    if not start["paused"] or start["admitted"]:
        db.rollback()
        return "drain-required"
    if mode == "mixed_activation":
        db.execute("UPDATE service SET active=2 WHERE singleton=1")
        db.commit()
        os._exit(MIGRATION_EXIT[mode])
    db.execute("ALTER TABLE orders ADD COLUMN policy INTEGER NOT NULL DEFAULT 1 CHECK(policy IN (1,2))")
    db.execute("UPDATE service SET active=2 WHERE singleton=1")
    if mode == "before_activate":
        os._exit(MIGRATION_EXIT[mode])
    db.commit()
    if mode == "after_activate":
        os._exit(MIGRATION_EXIT[mode])
    return "activated"


def main(db_path, mode):
    """Open the frozen service image in an independent process."""
    with sqlite3.connect(Path(db_path), isolation_level=None) as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        db.execute("PRAGMA synchronous=FULL")
        result = active_state(db) if mode == "inspect" else migrate(db, mode)
        print(json.dumps(result))


if __name__ == "__main__":
    main(*sys.argv[1:])
