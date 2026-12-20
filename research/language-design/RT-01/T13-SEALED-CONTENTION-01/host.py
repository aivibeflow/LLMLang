"""Real SQLite client threads and native basket updates for a controlled batch."""
from collections import Counter
from contextlib import closing
import json
from pathlib import Path
from queue import Queue
import sqlite3
import subprocess
import sys
from threading import Thread


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def load(db):
    return {key: json.loads(value) for key, value in db.execute("SELECT kind, value FROM materialized")}


def store(db, state):
    db.executemany("INSERT OR REPLACE INTO materialized VALUES(?,?)",
                   ((key, canonical(value)) for key, value in state.items()))


def native(binary, totals, stock, action, quantities, member):
    arguments = [*totals, *stock, action, quantities[1], quantities[2], member]
    complete = subprocess.run([binary], input=",".join(map(str, arguments)) + "\n", text=True,
                              check=True, capture_output=True, timeout=10)
    assert not complete.stderr
    row = list(map(int, complete.stdout.split(",")))
    assert len(row) == 11
    return row[0], row[1:5], row[5:]


def calculate(binary, case, state, request, omit):
    rule = None if omit else case["axis"]
    scope = request["group"] if rule == "shared_key_rule" else 0
    key = f'{scope}:{request["key"]}'
    command = [request[name] for name in ("action", "order", "member", "lines")]
    known = state["journal"].get(key)
    if known is not None:
        return (known[1] if known[0] == command else [8, 0]), [0] * 4, state
    action, order, member, lines = command
    order_key = str(order)
    existing = state["orders"].get(order_key)
    amount = 0
    counts = [0] * 4
    if action == 0:
        demand = Counter()
        for product, count in lines:
            demand[product] += count
        if existing is not None:
            status = 2
        elif any(demand[index] > state["stock"][3 * (index - 1)] for index in (1, 2)):
            status = 3
        else:
            in_group = sum(sum(quantity for _, quantity in row["command"][3]) for row in state["orders"].values()
                           if row["phase"] == 1 and row["group"] == request["group"])
            if rule == "capacity_limit" and in_group + sum(demand.values()) > case["limit"]:
                status = 10
            else:
                amount, counts, state["stock"] = native(binary, case["totals"], state["stock"], 0, demand, member)
                state["orders"][order_key] = {"phase": 1, "net": amount, "group": request["group"],
                                              "command": command, "deadline": case["tick"] + 5}
                status = 1
    elif existing is None:
        status = 6
    elif existing["phase"] != 1:
        status = 7
    else:
        demand = Counter()
        for product, count in existing["command"][3]:
            demand[product] += count
        _, counts, state["stock"] = native(binary, case["totals"], state["stock"], action, demand, 0)
        existing["phase"] = action + 1
        status = 4 if action == 1 else 5
    reply = [status, amount]
    state["journal"][key] = [command, reply]
    return reply, counts, state


class Client:
    def __init__(self, path, binary, case, request, omit):
        self.actions = Queue()
        self.answers = Queue()
        self.thread = Thread(target=self.work, args=(path, binary, case, request, omit), daemon=True)
        self.thread.start()
        assert self.answers.get(timeout=20) == "ready"

    def call(self, name):
        self.actions.put(name)
        result = self.answers.get(timeout=20)
        if isinstance(result, Exception):
            raise result
        return result

    def close(self):
        if self.thread.is_alive():
            self.actions.put("close")
        self.thread.join(timeout=10)
        assert not self.thread.is_alive()

    def work(self, path, binary, case, request, omit):
        try:
            with closing(sqlite3.connect(path, isolation_level=None, timeout=0)) as db:
                assert db.execute("PRAGMA journal_mode").fetchone()[0] == "wal"
                db.execute("PRAGMA synchronous=FULL")
                self.answers.put("ready")
                for action in iter(self.actions.get, "close"):
                    if action == "commit":
                        db.commit()
                        self.answers.put("committed")
                    else:
                        try:
                            db.execute("BEGIN IMMEDIATE")
                        except sqlite3.OperationalError as error:
                            assert error.sqlite_errorcode == sqlite3.SQLITE_BUSY
                            self.answers.put("busy")
                            continue
                        reply, effects, state = calculate(binary, case, load(db), request, omit)
                        store(db, state)
                        self.answers.put([reply, effects])
        except Exception as error:
            self.answers.put(error)


def initialize(path, binary, case):
    totals = case["totals"]
    state = {"clock": case["tick"], "stock": [totals[0], 0, 0, totals[1], 0, 0],
             "orders": {}, "journal": {}, "events": []}
    starter = []
    with closing(sqlite3.connect(path, isolation_level=None)) as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        db.execute("PRAGMA synchronous=FULL")
        db.execute("CREATE TABLE materialized (kind TEXT PRIMARY KEY, value TEXT NOT NULL)")
        db.execute("BEGIN IMMEDIATE")
        for request in case["prefix"]:
            reply, effect, state = calculate(binary, case, state, request, True)
            starter.append([reply, effect])
        store(db, state)
        db.commit()
    return state, starter


def schedule_case(path, binary, case, omit):
    initial, starter = initialize(path, binary, case)
    requests = case["requests"]
    active = list(range(len(requests)))
    rule = None if omit else case["axis"]
    if rule == "batch_width":
        active = active[:case["limit"]]
    if rule == "precedence":
        active.sort(key=lambda actor: (-requests[actor]["priority"], actor))
    if rule == "cancellation_priority":
        active.sort(key=lambda actor: (requests[actor]["action"] != 1, actor))
    events = [["invoke", actor] for actor in range(len(requests))]
    replies, effects, clients = {}, {}, {}
    for actor in range(len(requests)):
        if actor not in active:
            events.extend((["refuse_width", actor], ["return", actor]))
            replies[str(actor)] = [9, 0]
            effects[str(actor)] = [0] * 4
    try:
        for actor in active:
            clients[actor] = Client(path, binary, case, requests[actor], omit)
        for index, actor in enumerate(active):
            reply, effect = clients[actor].call("stage")
            events.append(["stage", actor])
            for waiting in active[index + 1:]:
                assert clients[waiting].call("stage") == "busy"
                events.append(["busy", waiting])
            assert clients[actor].call("commit") == "committed"
            events.append(["commit", actor])
            replies[str(actor)], effects[str(actor)] = reply, effect
            events.append(["return", actor])
    finally:
        for client in clients.values():
            client.close()
    def read_once():
        result = subprocess.check_output([sys.executable, "-B", __file__, str(path)], timeout=15)
        return json.loads(result)

    # Two new observer processes read SQLite after every client has closed its connection.
    return {"initial": initial, "starter": starter, "events": events, "replies": replies, "effects": effects,
            "reopened": [read_once(), read_once()]}


if __name__ == "__main__":
    with closing(sqlite3.connect(Path(sys.argv[1]), isolation_level=None)) as connection:
        print(canonical(load(connection)))
