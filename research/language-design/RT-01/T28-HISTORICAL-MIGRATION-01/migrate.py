"""Stage a changed historical order schema in one local SQLite write transaction."""

import json
import os
from pathlib import Path
import sqlite3
import sys


def price(lines, member, policy):
    """Compute separate gross and applied rebate under the original stored policy."""
    if policy not in (1, 2):
        return None
    gross = sum(unit * count for _, unit, count in lines)
    threshold, ordinary = (1000, 100) if policy == 1 else (1500, 150)
    return gross, max(ordinary if gross >= threshold else 0, min(gross // 12, 250) if member else 0)


def run(db, mode):
    """Validate, copy and activate a complete generation or roll back its staged changes."""
    db.execute("BEGIN IMMEDIATE")
    active, paused = db.execute("SELECT active,paused FROM generation WHERE id=1").fetchone()
    if active == "B":
        db.rollback()
        return ["Ready", "existing"]
    if not paused:
        db.rollback()
        return ["Busy"]
    db.execute("""CREATE TABLE new_orders(id INTEGER PRIMARY KEY, basket TEXT NOT NULL, member INTEGER NOT NULL,
       policy INTEGER NOT NULL CHECK(policy IN (1,2)), gross INTEGER NOT NULL, rebate INTEGER NOT NULL,
       phase TEXT NOT NULL, deadline INTEGER)""")
    if mode == "row-0":
        os._exit(49)
    for position, (order, basket, member, policy, net, phase, deadline) in enumerate(db.execute(
            "SELECT id,basket,member,policy,net,phase,deadline FROM old_orders ORDER BY id"), 1):
        computed = price(json.loads(basket), member, 2 if mode == "current_policy_only" else policy)
        if computed is None or computed[0] - computed[1] != net:
            db.rollback()
            return ["Invalid", order]
        if mode == "lost_original_tag" and policy == 1 and computed == price(json.loads(basket), member, 2):
            policy = 2
        if mode != "mixed_activation" or position != 1:
            db.execute("INSERT INTO new_orders VALUES(?,?,?,?,?,?,?,?)",
                       (order, basket, member, policy, *computed, phase, deadline))
        if mode == f"row-{position}":
            os._exit(49)
    if mode == "rewrite_journal":
        db.execute("UPDATE journal SET reply='[3,0]' WHERE id=(SELECT min(id) FROM journal)")
    db.execute("UPDATE generation SET active='B' WHERE id=1")
    if mode == "before_switch_commit":
        os._exit(49)
    db.commit()
    if mode == "after_switch_commit":
        os._exit(50)
    return ["Ready", "activated"]


def main(path, mode):
    """Run one migration attempt in a separate process with an exact interruption point."""
    with sqlite3.connect(Path(path), isolation_level=None) as db:
        assert db.execute("PRAGMA journal_mode").fetchone()[0] == "wal"
        db.execute("PRAGMA synchronous=FULL")
        print(json.dumps(run(db, mode)))


if __name__ == "__main__":
    main(*sys.argv[1:])
