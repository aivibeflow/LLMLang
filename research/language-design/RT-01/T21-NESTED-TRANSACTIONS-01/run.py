"""Check SQLite nested savepoints against replayed balance and journal histories."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import sqlite3
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
INITIAL = (8, 0, 0)
BEGIN, COMMIT, ROLLBACK = ("begin",), ("commit",), ("rollback",)
VARIANTS = ("reference", "early_publish", "wrong_frame", "leaked_journal")


def digest(raw):
    """Identify exact fixture and observation bytes."""
    return sha256(raw).hexdigest()


def move(src, dst, q):
    """Construct the public integer transfer command."""
    return ("move", src, dst, q)


def rerun(initial, journal):
    """Replay the retained transfer sequence from the original balances."""
    balances = list(initial)
    for source, target, quantity in journal:
        assert balances[source] >= quantity
        balances[source] -= quantity
        balances[target] += quantity
    return tuple(balances)


def oracle(initial, history):
    """Track tentative journal prefixes and independently replay each visible balance snapshot."""
    outer, owner, stack = (), (), []
    results = []
    for action, *params in history:
        if action == "begin":
            if len(stack) == 3:
                status = "DepthLimit"
            else:
                stack.append(len(owner))
                status = "OK"
        elif not stack:
            status = "NoTransaction"
        elif action == "move":
            src, _, quantity = params
            if rerun(initial, owner)[src] < quantity:
                status = "Insufficient"
            else:
                owner = (*owner, tuple(params))
                status = "OK"
        else:
            saved = stack.pop()
            if action == "rollback":
                owner = owner[:saved]
            if not stack:
                outer = owner
            status = "OK"
        results.append((status, len(stack), (rerun(initial, outer), outer), (rerun(initial, owner), owner)))
    return results


def read_visible(db):
    """Read balances and the exact ordered transfer journal through one SQLite connection."""
    balances = tuple(value for value, in db.execute("SELECT count FROM accounts ORDER BY id"))
    journal = tuple(db.execute("SELECT source,target,quantity FROM transfers ORDER BY seq"))
    return balances, journal


def append(db, params):
    """Append a transfer to the current transaction journal without adjusting balances."""
    db.execute("INSERT INTO transfers(source,target,quantity) VALUES(?,?,?)", params)


def execute(owner, external, initial, history, variant, expected):
    """Run a real owner and external SQLite reader, crossing transaction scopes explicitly."""
    owner.execute("DELETE FROM transfers")
    owner.executemany("UPDATE accounts SET count=? WHERE id=?", ((qty, i) for i, qty in enumerate(initial)))
    depth = 0
    results = []
    try:
        for (action, *params), wanted in zip(history, expected, strict=True):
            if action == "begin":
                if depth == 3:
                    status = "DepthLimit"
                else:
                    owner.execute(f"SAVEPOINT frame{depth}")
                    depth += 1
                    status = "OK"
            elif depth == 0:
                status = "NoTransaction"
            elif action == "move":
                source, target, quantity = params
                available, = owner.execute("SELECT count FROM accounts WHERE id=?", (source,)).fetchone()
                if available < quantity:
                    status = "Insufficient"
                else:
                    owner.executemany("UPDATE accounts SET count=count+? WHERE id=?",
                                      ((-quantity, source), (quantity, target)))
                    append(owner, params)
                    status = "OK"
            else:
                depth -= 1
                if action == "commit" and depth and variant == "early_publish":
                    owner.execute("COMMIT")
                elif action == "rollback" and depth and variant == "wrong_frame":
                    owner.execute(f"ROLLBACK TO frame{depth - 1}")
                else:
                    leaked = None
                    if action == "rollback":
                        if variant == "leaked_journal":
                            leaked = owner.execute("SELECT source,target,quantity FROM transfers ORDER BY seq DESC LIMIT 1").fetchone()
                        owner.execute(f"ROLLBACK TO frame{depth}")
                    owner.execute(f"RELEASE frame{depth}")
                    if leaked is not None and owner.execute(
                            "SELECT source,target,quantity FROM transfers ORDER BY seq DESC LIMIT 1").fetchone() != leaked:
                        append(owner, leaked)
                status = "OK"
            seen = status, depth, read_visible(external), read_visible(owner)
            results.append(seen)
            if seen != wanted and variant != "reference":
                break
    finally:
        if owner.in_transaction:
            owner.rollback()
    return results


def histories():
    """Prepare exhaustive short commands plus explicit deeper public and boundary examples."""
    commands = (BEGIN, COMMIT, ROLLBACK, move(0, 1, 5), move(1, 2, 3), move(2, 0, 1))
    grid = [(start, trace) for start in (INITIAL, (1, 3, 2), (0, 0, 0), (20, 20, 20))
            for trace in product(commands, repeat=5)]
    pending = (BEGIN, move(0, 1, 5), BEGIN, move(1, 2, 3))
    grid.extend((INITIAL, pending + tail) for tail in (
        (COMMIT, ROLLBACK), (ROLLBACK, COMMIT), (BEGIN, BEGIN, move(1, 0, 1), ROLLBACK, COMMIT, COMMIT),
        (COMMIT, BEGIN, move(2, 1, 20), move(2, 1, 1), ROLLBACK, COMMIT),
        (COMMIT, *(BEGIN, ROLLBACK) * 12, ROLLBACK)))
    assert max(len(trace) for _, trace in grid) <= 32
    return grid


def main():
    """Compare actual savepoints and outsider visibility against all independent prefixes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    grid = histories()
    counts, earliest, streams = {}, {}, {}
    with TemporaryDirectory(prefix="llmlang-t21-") as folder:
        path = Path(folder) / "ledger.sqlite"
        with sqlite3.connect(path, isolation_level=None) as owner, sqlite3.connect(path, isolation_level=None) as external:
            assert owner.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
            owner.executescript("""CREATE TABLE accounts (id INTEGER PRIMARY KEY, count INTEGER NOT NULL CHECK(count>=0));
                INSERT INTO accounts VALUES (0,0),(1,0),(2,0);
                CREATE TABLE transfers (seq INTEGER PRIMARY KEY, source INTEGER NOT NULL, target INTEGER NOT NULL,
                quantity INTEGER NOT NULL CHECK(quantity BETWEEN 1 AND 20));""")
            domains = {"reference": grid}
            domains.update({variant: grid[-5:] for variant in VARIANTS[1:]})
            for variant, cases in domains.items():
                lines = []
                frequencies = Counter()
                for initial, trace in cases:
                    expected = oracle(initial, trace)
                    actual = execute(owner, external, initial, trace, variant, expected)
                    differences = [i for i, (seen, wanted) in enumerate(zip(actual, expected)) if seen != wanted]
                    if variant == "reference":
                        assert actual == expected
                    if differences:
                        idx = differences[0]
                        earliest.setdefault(variant, {"initial": initial, "prefix": trace[:idx + 1],
                                                      "expected": expected[idx], "observed": actual[idx]})
                    frequencies.update(histories=1, observations=len(actual), divergent_histories=bool(differences))
                    frequencies.update(row[0] for row in actual)
                    lines.append(json.dumps((initial, trace, actual), separators=(",", ":")))
                raw = ("\n".join(lines) + "\n").encode()
                counts[variant] = dict(frequencies) | {"sha256": digest(raw)}
                streams[variant] = raw
    assert set(earliest) == set(VARIANTS[1:])
    if args.generated:
        args.generated.mkdir()
        for variant, raw in streams.items():
            (args.generated / f"{variant}.jsonl.gz").write_bytes(gzip.compress(raw, mtime=0))
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "journal_mode": "wal", "observations": counts, "first_divergence": earliest,
                      "examples": [oracle(initial, history) for initial, history in grid[-5:]],
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), ROOT / "agent-test-tasks/examples/T21-nested-transactions.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
