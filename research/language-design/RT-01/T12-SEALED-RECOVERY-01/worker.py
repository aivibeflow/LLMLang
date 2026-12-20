"""Isolated SQLite worker computing real T08 operations inside one durable batch."""
from contextlib import closing
from copy import deepcopy
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys

SCHEMA = """
CREATE TABLE clock(id INTEGER PRIMARY KEY CHECK(id=1), tick INTEGER NOT NULL, head INTEGER NOT NULL);
CREATE TABLE stock(product INTEGER PRIMARY KEY, available INTEGER, held INTEGER, sold INTEGER);
CREATE TABLE orders(id INTEGER PRIMARY KEY, record TEXT NOT NULL, deadline INTEGER);
CREATE TABLE journal(id INTEGER PRIMARY KEY, command TEXT NOT NULL, reply TEXT NOT NULL, receipt TEXT NOT NULL);
CREATE TABLE events(seq INTEGER PRIMARY KEY, tick INTEGER NOT NULL, order_id INTEGER NOT NULL);
CREATE TABLE batches(id INTEGER PRIMARY KEY, delta TEXT NOT NULL);
CREATE TABLE checkpoints(id INTEGER PRIMARY KEY, content TEXT NOT NULL);
"""
EXIT_CODES = {"before_commit": 73, "after_commit": 74}


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def native(binary, totals, state, cmd):
    packet = [*totals, *state["stock"], *state["orders"][0], *state["orders"][1], *cmd]
    result = subprocess.run([binary, "reference"], input=",".join(map(str, packet)) + "\n",
                            text=True, capture_output=True, check=True, timeout=10)
    assert not result.stderr
    fields = list(map(int, result.stdout.strip().split(",")))
    assert len(fields) == 18
    state["stock"] = fields[2:8]
    state["orders"] = [fields[8:13], fields[13:18]]
    return fields[:2]


def read_state(db):
    tick, head = db.execute("SELECT tick, head FROM clock WHERE id=1").fetchone()
    stock = [value for row in db.execute("SELECT available,held,sold FROM stock ORDER BY product") for value in row]
    rows = list(db.execute("SELECT record,deadline FROM orders ORDER BY id"))
    journal = [[key, json.loads(cmd), json.loads(reply), json.loads(receipt)]
               for key, cmd, reply, receipt in db.execute("SELECT id,command,reply,receipt FROM journal ORDER BY id")]
    history = [list(row) for row in db.execute("SELECT seq,tick,order_id FROM events ORDER BY seq")]
    return {"tick": tick, "head": head, "stock": stock, "orders": [json.loads(row[0]) for row in rows],
            "deadlines": [row[1] for row in rows], "journal": journal, "history": history}


def write_domain(db, state):
    db.execute("INSERT OR REPLACE INTO clock VALUES(1,?,?)", (state["tick"], state["head"]))
    db.executemany("INSERT OR REPLACE INTO stock VALUES(?,?,?,?)",
                   ((i + 1, *state["stock"][i * 3:i * 3 + 3]) for i in range(2)))
    db.executemany("INSERT OR REPLACE INTO orders VALUES(?,?,?)",
                   ((i, encode(order), due) for i, (order, due) in
                    enumerate(zip(state["orders"], state["deadlines"], strict=True), 1)))


def first_records(db):
    return [row for (change,) in db.execute("SELECT delta FROM batches ORDER BY id")
            for row in json.loads(change)["journal_add"]]


def recover(db, axis, omit):
    latest, content = db.execute("SELECT id, content FROM checkpoints ORDER BY id DESC LIMIT 1").fetchone()
    materialized = json.loads(content)
    suffix = []
    for commit, payload in db.execute("SELECT id, delta FROM batches WHERE id > ? ORDER BY id", (latest,)):
        delta = json.loads(payload)
        materialized.update(delta["fields"])
        materialized["journal"] = sorted(materialized["journal"] + delta["journal_add"])
        materialized["history"].extend(delta["history_add"])
        suffix.append(commit)
    assert read_state(db) == materialized
    index = materialized["journal"]
    if axis == "journal_recovery":
        rows = first_records(db)
        assert sorted(rows) == materialized["journal"]
        if omit:
            last = db.execute("SELECT delta FROM batches ORDER BY id DESC LIMIT 1").fetchone()
            index = json.loads(last[0])["journal_add"] if last else []
        else:
            index = rows
    return materialized, {"checkpoint": latest, "suffix": suffix, "lookup_keys": sorted(row[0] for row in index)}


def initialize(db, totals):
    state = {"tick": 0, "head": 0, "stock": [totals[0], 0, 0, totals[1], 0, 0],
             "orders": [[0] * 5, [0] * 5], "deadlines": [None, None], "journal": [], "history": []}
    db.executescript(SCHEMA)
    db.execute("BEGIN IMMEDIATE")
    write_domain(db, state)
    db.execute("INSERT INTO checkpoints VALUES(0,?)", (encode(state),))
    db.commit()


def stage(db, old, state, new_journal, new_history, interval):
    write_domain(db, state)
    db.executemany("INSERT INTO journal VALUES(?,?,?,?)",
                   ((key, encode(cmd), encode(reply), encode(receipt))
                    for key, cmd, reply, receipt in new_journal))
    db.executemany("INSERT INTO events VALUES(?,?,?)", new_history)
    fields = {name: state[name] for name in ("tick", "head", "stock", "orders", "deadlines")
              if state[name] != old[name]}
    delta = {"fields": fields, "journal_add": new_journal, "history_add": new_history}
    db.execute("INSERT INTO batches VALUES(?,?)", (state["head"], encode(delta)))
    if interval and state["head"] % interval == 0:
        db.execute("INSERT INTO checkpoints VALUES(?,?)", (state["head"], encode(state)))


def output(reply, events, receipt, effected, cut=None):
    print(encode({"native_effects": effected, "reached_fault": cut}), file=sys.stderr, flush=True)
    if cut:
        os._exit(EXIT_CODES[cut])
    print(encode({"reply": reply, "events": events, "receipt": receipt}), flush=True)


def process(db, executable, params):
    axis, omit, limit = params["axis"], params["omit"], params["limit"]
    event = params["event"]
    tick, key, command = event["tick"], event["key"], event["command"]
    db.execute("BEGIN IMMEDIATE")
    base, recovered = recover(db, axis, omit)
    state = deepcopy(base)
    old = next((row for row in state["journal"] if row[0] == key), None)
    if tick < state["tick"]:
        if axis == "replay_boundary" and not omit and old is not None:
            reply = old[2] if old[1] == command else [8, 0]
        else:
            reply = [12, 0]
        db.rollback()
        output(reply, [], None, [])
        return
    if old is not None and key not in recovered["lookup_keys"]:
        db.rollback()
        output([13, 0], [], None, [])
        return

    state["tick"] = tick
    state["head"] += 1
    events, effects = [], []
    start = limit if axis == "event_numbering" and not omit else 1
    next_seq = state["history"][-1][0] + 1 if state["history"] else start
    for index, row in enumerate(state["orders"]):
        if row[0] != 1 or state["deadlines"][index] > tick:
            continue
        assert native(executable, params["totals"], state, [1, index + 1, 0, 0, 0]) == [4, 0]
        state["orders"][index][0] = 4
        effects.append(["expire", index + 1])
        events.append([next_seq + len(events), tick, index + 1])
    state["history"].extend(events)
    cursor = state["history"][-1][0] if state["history"] else start - 1
    receipt = [state["head"], cursor] if axis == "acknowledgment" else None
    new_journal = []
    if command is None:
        reply = None
    elif old is not None:
        equal = old[1] == command
        reply = old[2] if equal else [8, 0]
        if axis == "acknowledgment" and equal and not omit:
            receipt = old[3]
    else:
        reply = native(executable, params["totals"], state, command)
        effects.append(["command", command[1]])
        if reply[0] == 1:
            state["deadlines"][command[1] - 1] = tick + 5
        durable_receipt = receipt if axis == "acknowledgment" and not omit else None
        new_journal = [[key, command, reply, durable_receipt]]
        state["journal"] = sorted(state["journal"] + new_journal)
    interval = limit if axis == "checkpoint_interval" and not omit else 0
    stage(db, base, state, new_journal, events, interval)
    if params["cut"] == "before_commit":
        output(reply, events, receipt, effects, "before_commit")
    db.commit()
    output(reply, events, receipt, effects, params["cut"])


def main(path, executable, operation):
    args = json.load(sys.stdin)
    with closing(sqlite3.connect(Path(path), isolation_level=None)) as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        db.execute("PRAGMA synchronous=FULL")
        assert db.execute("PRAGMA synchronous").fetchone()[0] == 2
        if operation == "init":
            initialize(db, args["totals"])
        elif operation == "read":
            state, info = recover(db, args["axis"], args["omit"])
            print(encode({"state": state, "recovery": info}))
        else:
            process(db, Path(executable), args)


if __name__ == "__main__":
    main(*sys.argv[1:])
