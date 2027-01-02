"""Ordinary host SQLite cutover and active-generation native quotation."""
from contextlib import closing
import ctypes
import json
import os
from pathlib import Path
import sqlite3
import sys

EXIT_FOR = {"before_activate": 61, "after_activate": 62}
SCHEMA = """
CREATE TABLE service(id INTEGER PRIMARY KEY CHECK(id=1), active INTEGER, paused INTEGER, admitted INTEGER,
                     tick INTEGER, old_tag INTEGER, new_tag INTEGER);
CREATE TABLE stock(product INTEGER PRIMARY KEY, avail INTEGER, held INTEGER, sold INTEGER);
CREATE TABLE orders(id INTEGER PRIMARY KEY, phase INTEGER, product INTEGER, qty INTEGER, member INTEGER,
                    net INTEGER, deadline INTEGER);
CREATE TABLE journal(id INTEGER PRIMARY KEY, request TEXT, response TEXT);
CREATE TABLE events(seq INTEGER PRIMARY KEY, tick INTEGER, order_id INTEGER);
"""
CATALOG = (606, 250)


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def has_tags(db):
    return any(row[1] == "policy" for row in db.execute("PRAGMA table_info(orders)"))


def service(db):
    active, paused, admitted, tick, old, new = db.execute(
        "SELECT active,paused,admitted,tick,old_tag,new_tag FROM service WHERE id=1").fetchone()
    tagged = has_tags(db)
    consistent = (active == 1 and not tagged and old is None and new is None or
                  active == 2 and tagged and old is not None and new is not None and old != new)
    return {"active": active, "paused": bool(paused), "admitted": admitted, "tick": tick,
            "tags": [old, new], "tagged": tagged, "consistent": consistent}


def inspect(db):
    status = service(db)
    stock = [list(row) for row in db.execute("SELECT product,avail,held,sold FROM stock ORDER BY product")]
    projection = "policy" if status["tagged"] else "NULL"
    orders = [list(row) for row in db.execute(
        f"SELECT id,phase,product,qty,member,net,deadline,{projection} FROM orders ORDER BY id")]
    journal = [[key, json.loads(payload), json.loads(reply)]
               for key, payload, reply in db.execute("SELECT id,request,response FROM journal ORDER BY id")]
    events = [list(row) for row in db.execute("SELECT seq,tick,order_id FROM events ORDER BY seq")]
    return {"status": status, "stock": stock, "orders": orders, "journal": journal, "events": events}


def init(db, totals):
    db.executescript(SCHEMA)
    db.execute("BEGIN IMMEDIATE")
    db.execute("INSERT INTO service VALUES(1,1,0,0,0,NULL,NULL)")
    db.executemany("INSERT INTO stock VALUES(?,?,0,0)", enumerate(totals, 1))
    db.commit()


def activate(db, data):
    db.execute("BEGIN IMMEDIATE")
    status = service(db)
    if not status["consistent"]:
        db.rollback()
        return "mixed-refused"
    if status["active"] == 2:
        db.rollback()
        return "already-active"
    if status["admitted"] or not status["paused"]:
        db.rollback()
        return "drain-required"
    old, new = map(int, data["tags"])
    assert 1 <= old < new <= 1000
    db.execute(f"ALTER TABLE orders ADD COLUMN policy INTEGER NOT NULL DEFAULT {old}")
    db.execute("UPDATE service SET active=2,old_tag=?,new_tag=? WHERE id=1", (old, new))
    mode = data["mode"]
    if mode == "validate_failure":
        db.rollback()
        if data["reopen_old"]:
            db.execute("UPDATE service SET paused=0 WHERE id=1")
            return "old-resumed"
        return "old-paused"
    if mode == "before_activate":
        os._exit(EXIT_FOR[mode])
    db.commit()
    if mode == "after_activate":
        os._exit(EXIT_FOR[mode])
    return "activated"


def quote(path, product, quantity, member):
    fn = ctypes.CDLL(path).llmlang_c_checkout_quote
    fn.argtypes = (ctypes.c_int64, ctypes.c_int64, ctypes.c_bool)
    fn.restype = ctypes.c_int64
    return fn(CATALOG[product - 1], quantity, bool(member))


def reserve(db, row, status, libraries):
    order, product, amount, member = row
    if db.execute("SELECT 1 FROM orders WHERE id=?", (order,)).fetchone():
        return [2, 0], None
    available, = db.execute("SELECT avail FROM stock WHERE product=?", (product,)).fetchone()
    if available < amount:
        return [3, 0], None
    generation = status["active"]
    net = quote(libraries[str(generation)], product, amount, member)
    values = (order, 1, product, amount, member, net, status["tick"] + 5)
    if status["tagged"]:
        db.execute("INSERT INTO orders VALUES(?,?,?,?,?,?,?,?)", (*values, status["tags"][generation - 1]))
    else:
        db.execute("INSERT INTO orders VALUES(?,?,?,?,?,?,?)", values)
    db.execute("UPDATE stock SET avail=avail-?,held=held+? WHERE product=?", (amount, amount, product))
    return [1, net], generation


def command(db, event, libs):
    db.execute("BEGIN IMMEDIATE")
    status = service(db)
    if status["paused"] or not status["consistent"]:
        db.rollback()
        return {"reply": [12, 0], "events": [], "pricing_generation": None}
    tick, key, payload = event["tick"], event["key"], event["payload"]
    assert status["tick"] <= tick <= 1000
    assert status["admitted"] == 0
    db.execute("UPDATE service SET tick=? WHERE id=1", (tick,))
    status["tick"] = tick
    expired = []
    due = list(db.execute("SELECT id,product,qty FROM orders WHERE phase=1 AND deadline<=? ORDER BY id", (tick,)))
    for order, product, amount in due:
        db.execute("UPDATE orders SET phase=4 WHERE id=?", (order,))
        db.execute("UPDATE stock SET avail=avail+?,held=held-? WHERE product=?", (amount, amount, product))
        next_seq, = db.execute("SELECT coalesce(max(seq),0)+1 FROM events").fetchone()
        event_row = [next_seq, tick, order]
        db.execute("INSERT INTO events VALUES(?,?,?)", event_row)
        expired.append(event_row)
    old = db.execute("SELECT request,response FROM journal WHERE id=?", (key,)).fetchone()
    generation = None
    if payload is None:
        reply = None
    elif old is not None:
        reply = json.loads(old[1]) if json.loads(old[0]) == payload else [8, 0]
    else:
        reply, generation = reserve(db, payload, status, libs)
        db.execute("INSERT INTO journal VALUES(?,?,?)", (key, encode(payload), encode(reply)))
    db.commit()
    return {"reply": reply, "events": expired, "pricing_generation": generation}


def main(path, action):
    params = json.load(sys.stdin)
    with closing(sqlite3.connect(Path(path), isolation_level=None)) as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        db.execute("PRAGMA synchronous=FULL")
        assert db.execute("PRAGMA synchronous").fetchone()[0] == 2
        if action == "init":
            init(db, params["totals"])
            answer = "initialized"
        elif action == "inspect":
            answer = inspect(db)
        elif action == "migrate":
            answer = activate(db, params)
        elif action == "command":
            answer = command(db, params["event"], params["libs"])
        else:
            status = service(db)
            assert status["consistent"]
            if action == "pause":
                assert not status["admitted"]
                db.execute("UPDATE service SET paused=1,admitted=? WHERE id=1", (params["in_flight"],))
            elif action == "drain":
                assert status["paused"]
                db.execute("UPDATE service SET admitted=0 WHERE id=1")
            elif action == "resume":
                assert status["paused"] and not status["admitted"]
                db.execute("UPDATE service SET paused=0 WHERE id=1")
            else:
                raise ValueError(action)
            answer = action
        print(encode(answer), flush=True)


if __name__ == "__main__":
    main(*sys.argv[1:])
