"""Compare native visibility and rollback at a declared cancellation boundary."""

from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import sqlite3
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = HERE / "protocol.json"
BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
MODES = ("transaction", "compensate", "skip-compensation")
MOMENTS = ("initial", "between-writes", "before-settlement", "after-settlement")


def parse_protocol():
    """Admit the fixed typed transfer protocol and its ordered continuations."""
    document = json.loads(PROTOCOL.read_bytes())
    expected = [
        ["observe", MOMENTS[0]], ["debit", "sender"], ["observe", MOMENTS[1]],
        ["cancel-check", "transfer"], ["credit", "receiver"], ["observe", MOMENTS[2]],
        ["settle", "transfer"], ["observe", MOMENTS[3]],
    ]
    if document != {"schema": 1, "scope": "two-local-account-balances", "commands": expected}:
        raise ValueError("unsupported scope or protocol")
    return [tuple(command) for command in document["commands"]]


def balance(connection):
    """Read a consistent pair from one SQLite statement."""
    return [value for value, in connection.execute("SELECT balance FROM accounts ORDER BY id")]


def execute(path, operations, mode, sender, receiver, amount, cancelled, granted):
    """Replay the admitted protocol with a fresh writer and independent reader."""
    writer = sqlite3.connect(path, autocommit=True)
    reader = sqlite3.connect(path, autocommit=True)
    try:
        if writer.execute("PRAGMA journal_mode=WAL").fetchone() != ("wal",):
            raise ValueError("native WAL mode unavailable")
        reader.execute("PRAGMA query_only = ON")
        writer.execute("CREATE TABLE accounts (id INTEGER PRIMARY KEY, balance INTEGER NOT NULL CHECK (balance >= 0))")
        writer.executemany("INSERT INTO accounts VALUES (?, ?)", ((0, sender), (1, receiver)))
        trace = []
        observation = {}
        outcome = "ready" if granted and amount <= sender else "denied" if not granted else "underflow"
        valid = outcome == "ready"
        if valid and mode == "transaction":
            writer.execute("BEGIN IMMEDIATE")
        for kind, role in operations:
            if kind == "observe":
                observation[role] = balance(reader)
            elif kind == "debit" and valid:
                writer.execute("UPDATE accounts SET balance = balance - ? WHERE id = 0", (amount,))
                trace.append(["debit", amount])
            elif kind == "cancel-check" and valid:
                trace.append(["cancel-check", cancelled])
                if cancelled:
                    outcome = "cancelled"
            elif kind == "credit" and outcome == "ready":
                writer.execute("UPDATE accounts SET balance = balance + ? WHERE id = 1", (amount,))
                trace.append(["credit", amount])
            elif kind == "settle" and valid:
                if outcome == "ready":
                    if mode == "transaction":
                        writer.execute("COMMIT")
                    outcome = "committed"
                    trace.append(["commit"])
                elif mode == "transaction":
                    writer.execute("ROLLBACK")
                    trace.append(["rollback", amount])
                elif mode == "compensate":
                    writer.execute("UPDATE accounts SET balance = balance + ? WHERE id = 0", (amount,))
                    trace.append(["rollback", amount])
        return {"outcome": outcome, "reader": observation, "internal_trace": trace,
                "final": balance(writer)}
    finally:
        reader.close()
        writer.close()


def oracle(mode, sender, receiver, amount, cancelled, granted):
    """Compute observers and states algebraically, independently of the source loop."""
    initial = [sender, receiver]
    debited = [sender - amount, receiver]
    transferred = [sender - amount, receiver + amount]
    if not granted or amount > sender:
        state = dict.fromkeys(MOMENTS, initial)
        return {"outcome": "denied" if not granted else "underflow", "reader": state,
                "internal_trace": [], "final": initial}
    if cancelled:
        final = debited if mode == "skip-compensation" else initial
        trace = [["debit", amount], ["cancel-check", True]]
        if mode != "skip-compensation":
            trace.append(["rollback", amount])
        outcome = "cancelled"
    else:
        final = transferred
        trace = [["debit", amount], ["cancel-check", False], ["credit", amount], ["commit"]]
        outcome = "committed"
    if mode == "transaction":
        states = [initial, initial, initial, final]
    else:
        states = [initial, debited, debited if cancelled else transferred, final]
    return {"outcome": outcome, "reader": dict(zip(MOMENTS, states, strict=True)),
            "internal_trace": trace, "final": final}


def run():
    """Exercise all native paths and retain every observation and exact input."""
    operations = parse_protocol()
    records = []
    with TemporaryDirectory(prefix="llmlang-visibility-") as temporary:
        for index, (mode, sender, receiver, amount, cancelled, granted) in enumerate(product(
            MODES, (0, 1, 3), (0, 2), (1, 2), (False, True), (False, True),
        )):
            inputs = (mode, sender, receiver, amount, cancelled, granted)
            actual = execute(Path(temporary) / f"{index}.db", operations, *inputs)
            expected = oracle(*inputs)
            if actual != expected:
                raise ValueError(f"Native observation differs for {inputs}: {actual!r} vs {expected!r}")
            early = any(actual["reader"][moment] != [sender, receiver]
                        for moment in ("between-writes", "before-settlement"))
            restored = actual["outcome"] != "cancelled" or actual["final"] == [sender, receiver]
            records.append({
                "mode": mode, "initial": [sender, receiver], "amount": amount, "cancelled": cancelled,
                "granted": granted, "early_visibility": early, "restored_if_cancelled": restored, **actual,
            })
    summary = {
        mode: {
            "cases": sum(row["mode"] == mode for row in records),
            "early_visibility": sum(row["early_visibility"] for row in records if row["mode"] == mode),
            "cancelled": sum(row["outcome"] == "cancelled" for row in records if row["mode"] == mode),
            "failed_restoration": sum(not row["restored_if_cancelled"] for row in records if row["mode"] == mode),
        }
        for mode in MODES
    }
    with sqlite3.connect(":memory:") as connection:
        sqlite = connection.execute("SELECT sqlite_source_id()").fetchone()[0]
    return {
        "baseline": BASELINE, "platform": f"{platform.system()} {platform.machine()} {platform.release()}",
        "python": platform.python_version(), "sqlite_source_id": sqlite,
        "protocol_sha256": sha256(PROTOCOL.read_bytes()).hexdigest(),
        "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "summary": summary, "cases": records,
    }


if __name__ == "__main__":
    print(json.dumps(run(), indent=2, sort_keys=True))
