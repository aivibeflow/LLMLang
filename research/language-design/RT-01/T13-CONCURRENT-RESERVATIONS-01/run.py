"""Check bounded reservation writer histories against independent legal serial orders."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
from itertools import permutations
import json
import os
from pathlib import Path
import platform
from queue import Queue
import runpy
import sqlite3
import subprocess
from tempfile import TemporaryDirectory
from threading import Thread

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T12 = HERE.parent / "T12-DURABLE-EXPIRY-01/run.py"
DURABLE = runpy.run_path(str(T12))
T11 = DURABLE["MODULE"]
DOMAIN, STOCK, PRICE = T11["DOMAIN"], T11["STOCK"], T11["PRICE"]
LEDGER = runpy.run_path(str(T12.parent / "ledger.py"))
TOTALS = (1, 0)
TICK = 4


def fingerprint(data):
    """Identify an exact native or model evidence input."""
    return sha256(data).hexdigest()


def initial(held):
    """Seed a consistent same-tick one-unit fixture before either competing client starts."""
    if not held:
        return {"tick": TICK, "stock": [1, 0, 0, 0, 0, 0], "orders": [list(DOMAIN["EMPTY"])] * 2,
                "deadlines": [None, None], "journal": [], "history": []}
    return {"tick": TICK, "stock": [0, 1, 0, 0, 0, 0], "orders": [[1, 1, 1, 0, 606], list(DOMAIN["EMPTY"])],
            "deadlines": [9, None], "journal": [[1, list(T11["reserve"](1)), [1, 606]]], "history": []}


def native(binary, state, command):
    """Run exactly the compiled T08 domain command on the live committed snapshot."""
    row = (*TOTALS, *state["stock"], *state["orders"][0], *state["orders"][1], *command)
    text = ",".join(map(str, row)) + "\n"
    call = subprocess.run([binary, "reference"], input=text, text=True, capture_output=True, check=True, timeout=15)
    assert not call.stderr
    result = list(map(int, call.stdout.strip().split(",")))
    assert len(result) == 18
    return result[:2], result[2:8], [result[8:13], result[13:18]]


def candidate(binary, before, request, ignore_replay=False):
    """Apply a new native command or preserve the first reply and full durable state."""
    key, command = request
    saved = {row[0]: row[1:] for row in before["journal"]}.get(key)
    if saved and not ignore_replay:
        payload, reply = saved
        return (reply if list(command) == payload else [8, 0]), before
    reply, stock, orders = native(binary, before, command)
    deadlines = list(before["deadlines"])
    if reply[0] == 1:
        deadlines[command[1] - 1] = TICK + 5
    journal = sorted([*before["journal"], (key, list(command), reply)], key=lambda entry: entry[0]) if saved is None else before["journal"]
    return reply, before | {"stock": stock, "orders": orders, "deadlines": deadlines, "journal": journal}


class Client:
    """One real SQLite writer thread under a deterministic test scheduler."""

    def __init__(self, path, binary, request):
        self.commands = Queue()
        self.answers = Queue()
        self.thread = Thread(target=self.worker, args=(path, binary, request), daemon=True)
        self.thread.start()
        assert self.answers.get(timeout=20) == "ready"

    def command(self, action):
        """Advance one actor by one scheduled database step."""
        self.commands.put(action)
        reply = self.answers.get(timeout=30)
        if isinstance(reply, Exception):
            raise reply
        return reply

    def close(self):
        """Stop the fixture actor and ensure no worker remains after its controlled history."""
        if self.thread.is_alive():
            self.commands.put("close")
        self.thread.join(timeout=10)
        assert not self.thread.is_alive()

    def worker(self, path, binary, request):
        """Own a distinct SQLite connection and hold a writer lock across a test barrier."""
        try:
            with sqlite3.connect(path, isolation_level=None, timeout=0) as db:
                assert db.execute("PRAGMA journal_mode").fetchone()[0] == "wal"
                db.execute("PRAGMA synchronous=FULL")
                earlier = LEDGER["read"](db)
                self.answers.put("ready")
                while (action := self.commands.get()) != "close":
                    if action == "commit":
                        db.commit()
                        self.answers.put("committed")
                        continue
                    try:
                        db.execute("BEGIN IMMEDIATE")
                    except sqlite3.OperationalError as error:
                        assert error.sqlite_errorcode == sqlite3.SQLITE_BUSY
                        self.answers.put("busy")
                        continue
                    beginning = earlier if action == "stale" else LEDGER["read"](db)
                    reply, after = candidate(binary, beginning, request, ignore_replay=action == "ignore_replay")
                    LEDGER["domain"](db, after)
                    LEDGER["journal"](db, after)
                    self.answers.put(reply)
        except Exception as error:
            self.answers.put(error)


def serial(before, requests, order):
    """Explain one candidate linearization with independent order-map and first-payload logic."""
    orders = tuple(tuple(row) for row in before["orders"])
    saved = {key: (tuple(payload), tuple(reply)) for key, payload, reply in before["journal"]}
    deadlines = list(before["deadlines"])
    replies = {}
    for actor in order:
        key, command = requests[actor]
        first = saved.get(key)
        if first is not None:
            replies[actor] = first[1] if first[0] == command else (8, 0)
        else:
            reply, orders = DOMAIN["step"](TOTALS, orders, command)
            replies[actor] = reply
            saved[key] = (command, reply)
            if reply[0] == 1:
                deadlines[command[1] - 1] = TICK + 5
    final = before | {"stock": DOMAIN["derive_stock"](TOTALS, orders), "orders": orders, "deadlines": deadlines,
                      "journal": sorted((key, *value) for key, value in saved.items())}
    return replies, DURABLE["frozen"](final)


def execute(path, binary, before, requests, schedule, mode, overlapping):
    """Run one writer history, then independently enumerate all orders permitted by real-time intervals."""
    DURABLE["process"](path, "init", before)
    clients = []
    starts, ends, replies, events = {}, {}, {}, []
    if overlapping:
        for actor in range(len(requests)):
            starts[actor] = len(events)
            events.append(("invoke", actor))
    busy = 0
    try:
        for request in requests:
            clients.append(Client(path, binary, request))
        for position, actor in enumerate(schedule):
            if not overlapping:
                starts[actor] = len(events)
                events.append(("invoke", actor))
            operation = mode if position == 1 and mode in {"stale", "ignore_replay"} else "stage"
            reply = clients[actor].command(operation)
            assert isinstance(reply, list)
            events.append(("stage", actor))
            if overlapping:
                for waiting in schedule[position + 1:]:
                    assert clients[waiting].command("stage") == "busy"
                    events.append(("busy", waiting))
                    busy += 1
            assert clients[actor].command("commit") == "committed"
            events.append(("commit", actor))
            if not (position == 1 and mode == "missing_reply"):
                replies[actor] = tuple(reply)
                ends[actor] = len(events)
                events.append(("return", actor))
    finally:
        for client in clients:
            client.close()
    durable = DURABLE["inspect"](path)
    assert DURABLE["inspect"](path) == durable
    assert starts.keys() == set(range(len(requests)))
    precedence = {(left, right) for left in ends for right in starts if ends[left] < starts[right]}
    witnesses, prefix_witnesses = [], []
    for ordering in permutations(range(len(clients))):
        if all(ordering.index(left) < ordering.index(right) for left, right in precedence):
            serial_replies, serial_state = serial(before, requests, ordering)
            if serial_state == durable and all(serial_replies[actor] == reply for actor, reply in replies.items()):
                prefix_witnesses.append(ordering)
                if serial_replies == replies:
                    witnesses.append(ordering)
    complete = len(replies) == len(requests)
    assert busy == (len(clients) * (len(clients) - 1) // 2 if overlapping else 0)
    return {"schedule": schedule, "mode": mode, "overlapping": overlapping, "events": events,
            "replies": replies, "durable_state": durable, "happens_before": sorted(precedence),
            "complete": complete, "busy": busy, "writer_steps": 2 * len(clients) + busy, "serial_witnesses": witnesses,
            "observed_prefix_witnesses": prefix_witnesses}


def experiment(binary, work):
    """Test every commit order for singleton races and a nonoverlap precedence control."""
    one, two = T11["reserve"](1), T11["reserve"](2)
    cases = {
        "final_unit": (False, ((1, one), (2, two))),
        "identical_retry": (False, ((1, one), (1, one))),
        "key_conflict": (False, ((1, one), (1, T11["reserve"](1, 1)))),
        "cancel_or_ship": (True, ((2, T11["cancel"](1)), (3, (2, 1, 0, 0, 0)))),
        "three_clients": (False, ((1, one), (2, two), (1, one))),
    }
    rows = {}
    for name, (held, commands) in cases.items():
        for order in permutations(range(len(commands))):
            label = name + "-" + "".join(map(str, order))
            row = execute(work / f"{label}.sqlite", binary, initial(held), commands, order, "normal", True)
            assert row["complete"] and order in row["serial_witnesses"] and not row["happens_before"]
            rows[label] = row
    commands = cases["final_unit"][1]
    sequence = execute(work / "sequential.sqlite", binary, initial(False), commands, (0, 1), "normal", False)
    assert sequence["happens_before"] == [(0, 1)] and sequence["serial_witnesses"] == [(0, 1)]
    rows["nonoverlap"] = sequence
    negative = {}
    for bad, request_name in (("stale", "final_unit"), ("ignore_replay", "identical_retry"), ("missing_reply", "final_unit")):
        commands = cases[request_name][1]
        row = execute(work / f"{bad}.sqlite", binary, initial(False), commands, (0, 1), bad, True)
        assert not row["serial_witnesses"] and row["complete"] == (bad != "missing_reply")
        assert bool(row["observed_prefix_witnesses"]) == (bad == "missing_reply")
        negative[bad] = row
    return {"cases": cases, "histories": rows, "negative": negative}


def main():
    """Replay every bounded thread/transaction history over both native dependency builds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    rustc = os.environ.get("RUSTC", "rustc")
    with TemporaryDirectory(prefix="llmlang-t13-") as directory:
        work = Path(directory)
        try:
            with STOCK["server"](args.server, work / "catalog") as client:
                edited = STOCK["author"](client, "reference", False)
                stock = client.call("commit_workspace", STOCK["scope"](edited))
                _, price_ids = PRICE["provider"](client, "base")
                caller = PRICE["consumer"](client, "checkout", "1", price_ids)
                PRICE["check_call"](PRICE["observe"](client, caller), caller["identities"]["function"], price_ids)
                checkout = PRICE["commit"](client, caller, "1")
                archive = json.loads((T11["T08"].parent / "evidence.json").read_bytes())
                assert edited["identities"] == archive["stock_ids"] and price_ids == archive["pricing_ids"]
                assert caller["identities"] == archive["checkout_ids"]
                results = []
                for optimize in (False, True):
                    stage = work / str(optimize)
                    stage.mkdir()
                    binary = DOMAIN["build"](client, stock, checkout, optimize, stage, rustc)
                    results.append(experiment(binary, stage))
        finally:
            STOCK["shutdown_suite_daemons"]()
    assert results[0] == results[1]
    pos = results[0]["histories"]
    counts = Counter(row["writer_steps"] for row in pos.values())
    assert len(pos) == 15 and sum(row["busy"] for row in pos.values()) == 26 and counts == {5: 8, 9: 6, 4: 1}
    with sqlite3.connect(":memory:") as db:
        source_id, = db.execute("SELECT sqlite_source_id()").fetchone()
    print(json.dumps({"server_revision": STOCK["PIN"], "server_sha256": fingerprint(args.server.read_bytes()),
                      "python": platform.python_version(), "sqlite": sqlite3.sqlite_version, "sqlite_source_id": source_id,
                      "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
                      "optimizations": ["O0", "O3"], "histories_per_optimization": len(pos),
                      "writer_step_counts": counts,
                      "busy_attempts": sum(row["busy"] for row in pos.values()), "observations": results[0],
                      "stock_ids": edited["identities"], "pricing_ids": price_ids, "checkout_ids": caller["identities"],
                      "sources_sha256": {str(path.relative_to(ROOT)): fingerprint(path.read_bytes()) for path in (
                          Path(__file__), T12, T12.parent / "ledger.py", T11["T08"],
                          ROOT / "agent-test-tasks/examples/T13-concurrent-reservations.md")},
                     }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
