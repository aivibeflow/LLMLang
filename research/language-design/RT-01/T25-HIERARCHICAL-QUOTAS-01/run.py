"""Check overlapping hierarchical quota admissions and one-time settlement in SQLite."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import sqlite3
from tempfile import TemporaryDirectory
from threading import Event

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PATHS = {3: (3, 1, 0), 4: (4, 1, 0), 5: (5, 2, 0), 6: (6, 2, 0)}
VARIANTS = ("reference", "missing_ancestor", "partial_denial", "repeat_settlement", "refund_cancelled_work")


def digest(data):
    """Identify exact source and observation bytes."""
    return sha256(data).hexdigest()


def start(ticket, leaf, slots, budget):
    """Construct an exact admission request."""
    return ("start", ticket, leaf, slots, budget)


def settle(ticket, used, outcome):
    """Construct a completion or cancellation with the observed work usage."""
    return ("settle", ticket, used, outcome)


def usage(tickets):
    """Independently derive all node counts from immutable ticket admission and final outcome."""
    nodes = [[0, 0, 0] for _ in range(7)]
    for leaf, slots, reservation, used, outcome in tickets.values():
        for node in PATHS[leaf]:
            if outcome is None:
                nodes[node][0] += slots
                nodes[node][1] += reservation
            else:
                nodes[node][2] += used
    return tuple(map(tuple, nodes))


def view(tickets):
    """Project both ticket and node records for the reference transaction history."""
    return usage(tickets), tuple((ticket, *record) for ticket, record in sorted(tickets.items()))


def model(caps, tickets, command):
    """Apply the public precedence rule and independently reconstruct the changed state."""
    action, ticket, *args = command
    if action == "start":
        leaf, slots, budget = args
        counts = usage(tickets)
        if ticket in tickets:
            return "Duplicate", tickets
        if any(counts[node][0] + slots > caps[node][0] or counts[node][1] + counts[node][2] + budget > caps[node][1]
               for node in PATHS[leaf]):
            return "Denied", tickets
        return "Admitted", tickets | {ticket: (leaf, slots, budget, None, None)}
    used, outcome = args
    if ticket not in tickets:
        return "Missing", tickets
    leaf, slots, reserved, _, closed = tickets[ticket]
    if closed is not None:
        return "Closed", tickets
    if used > reserved:
        return "Excess", tickets
    return "Settled", tickets | {ticket: (leaf, slots, reserved, used, outcome)}


def empty(db, caps):
    """Set known limits for a fresh isolated broker workload."""
    db.executescript("DELETE FROM tickets; DELETE FROM nodes;")
    db.executemany("INSERT INTO nodes VALUES(?,?,?,0,0,0)", ((i, *caps[i]) for i in range(7)))


def read(db):
    """Read exactly the published quota and ticket rows through an external connection."""
    return (tuple(db.execute("SELECT live,reserved,spent FROM nodes ORDER BY id")),
            tuple(db.execute("SELECT id,leaf,slots,budget,used,outcome FROM tickets ORDER BY id")))


def transact(db, command, variant):
    """Process one already-serialized admission or settlement under an open SQLite write transaction."""
    op, ticket, *args = command
    prior = db.execute("SELECT leaf,slots,budget,used,outcome FROM tickets WHERE id=?", (ticket,)).fetchone()
    if op == "start":
        if prior:
            return "Duplicate"
        leaf, slots, budget = args
        path = PATHS[leaf]
        checked = path[:1] if variant == "missing_ancestor" else path
        allowed = all(db.execute("SELECT live+? <= slot_cap AND reserved+spent+? <= work_cap FROM nodes WHERE id=?",
                                 (slots, budget, node)).fetchone()[0] for node in checked)
        if not allowed:
            if variant == "partial_denial":
                db.execute("UPDATE nodes SET live=live+?,reserved=reserved+? WHERE id=?", (slots, budget, leaf))
            return "Denied"
        db.executemany("UPDATE nodes SET live=live+?,reserved=reserved+? WHERE id=?",
                       ((slots, budget, node) for node in path))
        db.execute("INSERT INTO tickets VALUES(?,?,?,?,NULL,NULL)", (ticket, leaf, slots, budget))
        return "Admitted"
    if prior is None:
        return "Missing"
    leaf, slots, budget, _, outcome = prior
    used, new_outcome = args
    if outcome is not None and variant != "repeat_settlement":
        return "Closed"
    if used > budget:
        return "Excess"
    charged = 0 if variant == "refund_cancelled_work" and new_outcome == "Cancelled" else used
    db.executemany("UPDATE nodes SET live=live-?,reserved=reserved-?,spent=spent+? WHERE id=?",
                   ((slots, budget, charged, node) for node in PATHS[leaf]))
    db.execute("UPDATE tickets SET used=?,outcome=? WHERE id=?", (used, new_outcome, ticket))
    return "Settled"


def apply(db, command, variant):
    """Wrap each sequential broker operation in an atomic write transaction."""
    db.execute("BEGIN IMMEDIATE")
    try:
        reply = transact(db, command, variant)
        db.commit()
        return reply
    except Exception:
        db.rollback()
        raise


def overlap(path, first, second, variant):
    """Schedule two real clients to contend for SQLite's writer lock and retry after release."""
    locked, attempted, committed = Event(), Event(), Event()
    trace = []

    def writer():
        """Hold the first admission's write transaction until the contender actually attempts entry."""
        with sqlite3.connect(path, isolation_level=None) as db:
            db.execute("BEGIN IMMEDIATE")
            trace.append("first_locked")
            locked.set()
            assert attempted.wait(3)
            answer = transact(db, first, variant)
            db.commit()
            trace.append("first_commit")
            committed.set()
            return answer

    def contender():
        """Observe contention as SQLITE_BUSY and then retry against committed counts."""
        assert locked.wait(3)
        try:
            with sqlite3.connect(path, isolation_level=None, timeout=0) as db:
                try:
                    db.execute("BEGIN IMMEDIATE")
                except sqlite3.OperationalError as error:
                    assert error.sqlite_errorcode == sqlite3.SQLITE_BUSY
                    trace.append("second_busy")
                else:
                    raise AssertionError("second writer entered while the first lock was held")
        finally:
            attempted.set()
        assert committed.wait(3)
        with sqlite3.connect(path, isolation_level=None) as db:
            answer = apply(db, second, variant)
        trace.append("second_commit")
        return answer

    with ThreadPoolExecutor(max_workers=2) as workers:
        left, right = workers.submit(writer), workers.submit(contender)
        replies = left.result(timeout=8), right.result(timeout=8)
    assert trace == ["first_locked", "second_busy", "first_commit", "second_commit"]
    return replies, trace


def caps(root=(20, 20), a=(20, 20), b=(20, 20), leaves=(20, 20)):
    """Supply one limit pair per ancestor and leaf in canonical ID order."""
    return (root, a, b, leaves, leaves, leaves, leaves)


def histories():
    """Prepare public end-to-end controls and exhaustive short sequential command lists."""
    actions = (start(1, 3, 1, 2), start(2, 4, 2, 1), start(1, 5, 1, 3), start(2, 6, 1, 2),
               settle(1, 1, "Done"), settle(1, 2, "Cancelled"), settle(2, 3, "Done"))
    cases = [(limits, trace) for limits, trace in product((
        caps(root=(2, 3)), caps(a=(2, 3), b=(1, 2)), caps(leaves=(1, 2))), product(actions, repeat=4))]
    example = (start(1, 3, 2, 4), start(2, 5, 2, 2), settle(1, 3, "Cancelled"), start(2, 5, 2, 2),
               start(3, 6, 1, 1), settle(1, 0, "Cancelled"))
    controls = [(caps(root=(5, 5)), example), (caps(), (start(8, 3, 5, 5), settle(8, 5, "Done"), settle(8, 2, "Done")))]
    limits = [(caps(root=(0, 20)), (start(1, 3, 5, 5), settle(1, 0, "Cancelled"))),
              (caps(root=(20, 0)), (start(1, 3, 5, 5), settle(1, 0, "Cancelled"))),
              (caps(), (start(8, 6, 5, 5), settle(8, 0, "Cancelled"), start(8, 6, 1, 1)))]
    return cases + controls + limits, controls


def races():
    """Exercise sibling and cousin overlap, two writer orders and a repeated ticket identity."""
    for left, right in ((3, 4), (3, 5), (4, 6)):
        for constrained in ("root_slot", "root_work", "group_slot", "group_work", "duplicate"):
            root = (1, 20) if constrained == "root_slot" else (20, 1) if constrained == "root_work" else (20, 20)
            group = (1, 20) if constrained == "group_slot" else (20, 1) if constrained == "group_work" else (20, 20)
            pair = (start(1, left, 1, 1), start(1 if constrained == "duplicate" else 2, right, 1, 1))
            for first, second in (pair, tuple(reversed(pair))):
                yield constrained, caps(root, group), first, second


def main():
    """Run sequential and joined admission observations and compare all row state."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    matrix, controls = histories()
    outcome, data = {}, {}
    with TemporaryDirectory(prefix="llmlang-t25-") as folder:
        path = Path(folder) / "broker.sqlite"
        with sqlite3.connect(path, isolation_level=None) as writer, sqlite3.connect(path, isolation_level=None) as outside:
            assert writer.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
            writer.executescript("""CREATE TABLE nodes(id INTEGER PRIMARY KEY, slot_cap INTEGER NOT NULL, work_cap INTEGER NOT NULL,
              live INTEGER NOT NULL, reserved INTEGER NOT NULL, spent INTEGER NOT NULL);
              CREATE TABLE tickets(id INTEGER PRIMARY KEY, leaf INTEGER NOT NULL, slots INTEGER NOT NULL, budget INTEGER NOT NULL,
              used INTEGER, outcome TEXT);""")
            for variant in VARIANTS:
                rows, counts, first = [], Counter(), None
                for limits, trace in (matrix if variant == "reference" else controls):
                    empty(writer, limits)
                    tickets = {}
                    history = []
                    for index, command in enumerate(trace, 1):
                        desired, tickets = model(limits, tickets, command)
                        expected = (desired, view(tickets))
                        actual = (apply(writer, command, variant), read(outside))
                        history.append(actual)
                        counts[actual[0]] += 1
                        if actual != expected:
                            assert variant != "reference"
                            first = first or {"caps": limits, "prefix": trace[:index], "expected": expected, "actual": actual}
                            counts["divergent_histories"] += 1
                            break
                    counts.update(histories=1, observations=len(history))
                    rows.append(json.dumps((limits, trace, history), separators=(",", ":")))
                assert (first is None) == (variant == "reference")
                raw = ("\n".join(rows) + "\n").encode()
                data[variant] = raw
                outcome[variant] = dict(counts) | {"sha256": digest(raw), "first": first}
            joined = []
            for name, limits, first, second in races():
                empty(writer, limits)
                replies, order_trace = overlap(path, first, second, "reference")
                a, tickets = model(limits, {}, first)
                b, tickets = model(limits, tickets, second)
                final = read(outside)
                assert replies == (a, b) and final == view(tickets)
                joined.append({"name": name, "caps": limits, "commands": (first, second), "replies": replies,
                               "events": order_trace, "final": final})
    if args.generated:
        args.generated.mkdir()
        for variant, raw in data.items():
            (args.generated / f"{variant}.jsonl.gz").write_bytes(gzip.compress(raw, mtime=0))
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "results": outcome, "joined": joined, "joined_histories": len(joined),
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), ROOT / "agent-test-tasks/examples/T25-hierarchical-quotas.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
