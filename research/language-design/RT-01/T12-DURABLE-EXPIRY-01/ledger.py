"""Deliberately crash a local SQLite fixture at the named transaction boundaries."""

import json
import os
from pathlib import Path
import sqlite3
import sys

SCHEMA = """
CREATE TABLE clock (singleton INTEGER PRIMARY KEY CHECK(singleton=1), tick INTEGER NOT NULL);
CREATE TABLE stock (product INTEGER PRIMARY KEY, available INTEGER NOT NULL, held INTEGER NOT NULL, sold INTEGER NOT NULL);
CREATE TABLE orders (id INTEGER PRIMARY KEY, value TEXT NOT NULL, deadline INTEGER);
CREATE TABLE journal (id INTEGER PRIMARY KEY, payload TEXT NOT NULL, reply TEXT NOT NULL);
CREATE TABLE events (seq INTEGER PRIMARY KEY, tick INTEGER NOT NULL, order_id INTEGER NOT NULL);
"""
EXIT_FOR = {"before_begin": 71, "after_domain": 72, "before_commit": 73, "after_commit": 74,
            "after_ack": 75, "ack_early": 76, "split_journal": 77}


def encode(value):
    """Store structured payload and reply fields without losing their ordered elements."""
    return json.dumps(value, separators=(",", ":"))


def acknowledge(reply, events):
    """Emit only the durable reply and the newly visible event list."""
    print(encode({"reply": reply, "events": events}), flush=True)


def stop(selected, position):
    """Interrupt this one process without unwinding or closing its database handle."""
    if selected == position:
        os._exit(EXIT_FOR[position])


def read(db):
    """Observe the recovered clock, all domain rows and the permanent ordered event history."""
    tick, = db.execute("SELECT tick FROM clock WHERE singleton=1").fetchone()
    stock = [cell for row in db.execute("SELECT available,held,sold FROM stock ORDER BY product") for cell in row]
    orders = list(db.execute("SELECT value,deadline FROM orders ORDER BY id"))
    journal = [(key, json.loads(payload), json.loads(reply)) for key, payload, reply in
               db.execute("SELECT id,payload,reply FROM journal ORDER BY id")]
    return {"tick": tick, "stock": stock, "orders": [json.loads(value) for value, _ in orders],
            "deadlines": [deadline for _, deadline in orders], "journal": journal,
            "history": list(db.execute("SELECT seq,tick,order_id FROM events ORDER BY seq"))}


def domain(db, desired):
    """Write the logical clock and the two stock and order records inside the active transaction."""
    db.execute("INSERT OR REPLACE INTO clock VALUES(1,?)", (desired["tick"],))
    db.executemany("INSERT OR REPLACE INTO stock VALUES(?,?,?,?)",
                   ((i + 1, *desired["stock"][i * 3:i * 3 + 3]) for i in range(2)))
    db.executemany("INSERT OR REPLACE INTO orders VALUES(?,?,?)",
                   ((i, encode(order), deadline) for i, (order, deadline) in
                    enumerate(zip(desired["orders"], desired["deadlines"], strict=True), 1)))


def journal(db, desired):
    """Append first-payload records and require that existing replies retain their exact values."""
    for key, payload, reply in desired["journal"]:
        row = (encode(payload), encode(reply))
        db.execute("INSERT OR IGNORE INTO journal VALUES(?,?,?)", (key, *row))
        assert db.execute("SELECT payload, reply FROM journal WHERE id=?", (key,)).fetchone() == row


def write(db, desired, mode):
    """Stage every operation effect in one transaction before allowing the acknowledgement."""
    stop(mode, "before_begin")
    if mode == "split_journal":
        db.execute("BEGIN IMMEDIATE")
        journal(db, desired)
        db.commit()
        stop(mode, "split_journal")
    db.execute("BEGIN IMMEDIATE")
    domain(db, desired)
    stop(mode, "after_domain")
    journal(db, desired)
    next_sequence, = db.execute("SELECT coalesce(max(seq),0)+1 FROM events").fetchone()
    events = [(index, desired["tick"], order) for index, order in enumerate(desired.get("events", []), next_sequence)]
    db.executemany("INSERT INTO events VALUES(?,?,?)", events)
    stop(mode, "before_commit")
    if mode == "ack_early":
        acknowledge(desired["reply"], events)
        stop(mode, "ack_early")
    db.commit()
    stop(mode, "after_commit")
    acknowledge(desired["reply"], events)
    stop(mode, "after_ack")


def retry(db, payload):
    """Use the recovered clock and first-key record for a retry at the already committed tick."""
    tick, key, command = payload["event"]
    recorded = read(db)
    if recorded["tick"] == tick:
        if command is None:
            acknowledge(None, [])
            return
        original = db.execute("SELECT payload,reply FROM journal WHERE id=?", (key,)).fetchone()
        if original is not None:
            acknowledge(json.loads(original[1]) if json.loads(original[0]) == command else [8, 0], [])
            return
    write(db, payload["desired"], "normal")


def main(db_path, operation):
    """Run one isolated database operation and close normally only when requested."""
    with sqlite3.connect(Path(db_path), isolation_level=None) as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        db.execute("PRAGMA synchronous=FULL")
        assert db.execute("PRAGMA synchronous").fetchone()[0] == 2
        if operation == "read":
            print(encode(read(db)))
        elif operation == "init":
            initial = json.load(sys.stdin)
            db.executescript(SCHEMA)
            db.execute("BEGIN IMMEDIATE")
            domain(db, initial)
            journal(db, initial)
            db.executemany("INSERT INTO events VALUES(?,?,?)", initial["history"])
            db.commit()
        elif operation == "retry":
            retry(db, json.load(sys.stdin))
        else:
            write(db, json.load(sys.stdin), operation)


if __name__ == "__main__":
    main(*sys.argv[1:])
