"""Check transactional event buffering against recomputed first-payload prefixes."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
from itertools import permutations, product
import json
from pathlib import Path
import platform
import sqlite3
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
VARIANTS = ("reference", "global_cursor", "overwrite_pending", "final_batch_total")


def digest(raw):
    """Identify exact input and observation bytes."""
    return sha256(raw).hexdigest()


def first_payloads(history):
    """Reconstruct the earliest arrival for each stream and sequence independently."""
    selected = {}
    for order, seq, delta in reversed(history):
        selected[order, seq] = delta
    return selected


def consecutive(first, order):
    """Find the maximal complete prefix by checking membership from sequence one."""
    return next((seq - 1 for seq in range(1, 9) if (order, seq) not in first), 8)


def oracle(history):
    """Recompute each full prefix from arrivals and preserve global log order across calls."""
    observed = []
    log = []
    for index, (order, seq, delta) in enumerate(history):
        previous = first_payloads(history[:index])
        current = first_payloads(history[:index + 1])
        pending = tuple(sorted((tag, n, value) for (tag, n), value in current.items() if n > consecutive(current, tag)))
        maxima = tuple(consecutive(current, tag) for tag in (1, 2))
        totals = tuple(sum(current[tag, n] for n in range(1, count + 1))
                       for tag, count in enumerate(maxima, 1))
        if (order, seq) in previous:
            response = ("Duplicate" if previous[order, seq] == delta else "Conflict", 0)
        else:
            moves = range(consecutive(previous, order) + 1, maxima[order - 1] + 1)
            for n in moves:
                value = sum(current[order, prefix] for prefix in range(1, n + 1))
                log.append((order, n, value))
            response = ("Applied", len(moves)) if moves else ("Buffered", 0)
        observed.append((response, totals, tuple(count + 1 for count in maxima), pending, tuple(log)))
    return observed


def submit(db, event, variant):
    """Retain a first payload and atomically drain just the newly connected prefix."""
    order, seq, delta = event
    db.execute("BEGIN IMMEDIATE")
    try:
        total, start = db.execute("SELECT total,next FROM cursor WHERE id=?", (order,)).fetchone()
        cursor = db.execute("SELECT next FROM cursor WHERE id=0").fetchone()[0] if variant == "global_cursor" else start
        saved = db.execute("SELECT delta FROM accepted WHERE id=? AND seq=?", (order, seq)).fetchone()
        if saved is not None:
            if variant == "overwrite_pending" and saved != (delta,) and seq >= start:
                db.execute("UPDATE accepted SET delta=? WHERE id=? AND seq=?", (delta, order, seq))
            db.commit()
            return ("Duplicate" if saved == (delta,) else "Conflict", 0)
        db.execute("INSERT INTO accepted VALUES(?,?,?)", event)
        count = 0
        applied = []
        while cursor <= 8:
            next_event = db.execute("SELECT delta FROM accepted WHERE id=? AND seq=?", (order, cursor)).fetchone()
            if next_event is None:
                break
            total += next_event[0]
            applied.append((order, cursor, total))
            count += 1
            cursor += 1
        if variant == "final_batch_total":
            applied = [(tag, index, total) for tag, index, _ in applied]
        db.executemany("INSERT INTO output(id,seq,total) VALUES(?,?,?)", applied)
        if count:
            db.execute("UPDATE cursor SET total=?,next=? WHERE id=?", (total, cursor, order))
            if variant == "global_cursor":
                db.execute("UPDATE cursor SET next=? WHERE id=0", (cursor,))
        db.commit()
        return ("Applied", count) if count else ("Buffered", 0)
    except Exception:
        db.rollback()
        raise


def snapshot(db, reply):
    """Observe both stream cursors, the exact pending set and global log from a separate connection."""
    totals, cursors = zip(*db.execute("SELECT total,next FROM cursor WHERE id IN (1,2) ORDER BY id"), strict=True)
    pending = tuple(db.execute("SELECT accepted.id,seq,delta FROM accepted JOIN cursor USING(id) "
                               "WHERE seq>=next ORDER BY accepted.id,seq"))
    log = tuple(db.execute("SELECT id,seq,total FROM output ORDER BY ordinal"))
    return reply, totals, cursors, pending, log


def workload():
    """Enumerate short arrival permutations with pending and applied repeats, plus exact long cases."""
    keys = ((1, 1), (1, 2), (1, 3), (2, 1), (2, 2))
    arrivals = []
    for ordering, values, choice in product(permutations(keys), ((-2, 5, 0, 4, -3), (0, 0, -10, -10, 10),
                                                                  (10, -10, 10, 0, 0)), range(5)):
        amounts = dict(zip(keys, values, strict=True))
        base = tuple((order, seq, amounts[order, seq]) for order, seq in ordering)
        order, seq, original = base[choice]
        conflict = (order, seq, original + 1 if original < 10 else original - 1)
        arrivals.append((*base[:choice + 1], base[choice], conflict, *base[choice + 1:], base[choice], conflict))
    example = ((1, 2, 5), (2, 1, 4), (1, 2, 6), (1, 1, -2), (1, 2, 5))
    complete = tuple((order, seq, (seq - 4) * (1 if order == 1 else -1)) for seq in range(8, 0, -1) for order in (1, 2))
    gap = ((2, 8, 0), (1, 1, 0), (1, 3, 0), (1, 1, 1), (2, 8, 0))
    cases = list(dict.fromkeys((*arrivals, example, complete + complete, gap)))
    assert max(map(len, cases)) == 32
    return cases


def cleanup(db):
    """Reset only the isolated experimental ledger between histories."""
    db.executescript("DELETE FROM output; DELETE FROM accepted; UPDATE cursor SET next=1,total=0;")


def check(db, outside, cases, variant):
    """Compare every recorded field and retain the first exact divergent prefix."""
    rows, differences, replies = [], Counter(), Counter()
    first = None
    for history, expected in cases:
        cleanup(db)
        observed = []
        for index, (event, wanted) in enumerate(zip(history, expected, strict=True), 1):
            actual = snapshot(outside, submit(db, event, variant))
            replies[actual[0][0]] += 1
            observed.append(actual)
            varied = [kind for kind, got, goal in zip(("reply", "totals", "cursors", "pending", "log"), actual, wanted, strict=True)
                      if got != goal]
            if varied:
                differences.update(["observations", *varied])
                if first is None:
                    first = {"prefix": history[:index], "observed": actual, "expected": wanted}
        rows.append(json.dumps(observed, separators=(",", ":")))
    raw = ("\n".join(rows) + "\n").encode()
    return raw, {"differences": differences, "replies": replies, "first": first, "sha256": digest(raw)}


def main():
    """Run the model and SQLite candidate on every public case and control."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    histories = workload()
    cases = [(trace, oracle(trace)) for trace in histories]
    results, observations = {}, {}
    with TemporaryDirectory(prefix="llmlang-t23-") as folder:
        path = Path(folder) / "event.sqlite"
        with sqlite3.connect(path, isolation_level=None) as owner, sqlite3.connect(path, isolation_level=None) as outside:
            assert owner.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
            owner.executescript("""CREATE TABLE cursor(id INTEGER PRIMARY KEY, next INTEGER NOT NULL, total INTEGER NOT NULL);
                INSERT INTO cursor VALUES(0,1,0),(1,1,0),(2,1,0);
                CREATE TABLE accepted(id INTEGER NOT NULL, seq INTEGER NOT NULL, delta INTEGER NOT NULL, PRIMARY KEY(id,seq));
                CREATE TABLE output (ordinal INTEGER PRIMARY KEY, id INTEGER NOT NULL, seq INTEGER NOT NULL, total INTEGER NOT NULL);""")
            for variant in VARIANTS:
                observations[variant], results[variant] = check(owner, outside, cases, variant)
                assert bool(results[variant]["differences"]) == (variant != "reference")
    inputs = (json.dumps(histories, separators=(",", ":")) + "\n").encode()
    if args.generated:
        args.generated.mkdir()
        (args.generated / "input.json.gz").write_bytes(gzip.compress(inputs, mtime=0))
        for variant, raw in observations.items():
            (args.generated / f"{variant}.jsonl.gz").write_bytes(gzip.compress(raw, mtime=0))
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version, "journal_mode": "wal",
                      "input_sha256": digest(inputs), "histories": len(cases), "calls_per_variant": sum(map(len, histories)),
                      "results": results, "examples": [trace for _, trace in cases[-3:]],
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), ROOT / "agent-test-tasks/examples/T23-out-of-order-events.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
