"""Exercise the fixed prepare/publish protocol in a disposable SQLite database."""

import json
import os
from pathlib import Path
import sqlite3
import sys


def write(path, flag, old, cut):
    """Run one real writer and exit without closing its database connection."""
    connection = sqlite3.connect(path, isolation_level=None)
    assert connection.execute("PRAGMA journal_mode=DELETE").fetchone() == ("delete",)
    connection.execute("PRAGMA synchronous=FULL")
    assert connection.execute("PRAGMA synchronous").fetchone() == (2,)
    connection.executescript(
        "BEGIN IMMEDIATE;"
        "CREATE TABLE visible (slot INTEGER PRIMARY KEY CHECK(slot=1),"
        "  marker INTEGER NOT NULL CHECK(marker IN (0,1)), value INTEGER NOT NULL);"
        "CREATE TABLE prepared (slot INTEGER PRIMARY KEY CHECK(slot=1), value INTEGER NOT NULL);"
        "CREATE TABLE commits (sequence INTEGER PRIMARY KEY, value INTEGER NOT NULL);"
    )
    connection.execute("INSERT INTO visible VALUES (1,0,?)", (old,))
    connection.execute("INSERT INTO commits VALUES (0,?)", (old,))
    connection.execute("COMMIT")
    if cut >= 1:
        connection.execute("BEGIN IMMEDIATE")
        connection.execute("INSERT INTO prepared VALUES (1,?)", (old + 1,))
        connection.execute("COMMIT")
    if flag and cut == 2:
        connection.execute("BEGIN IMMEDIATE")
        prepared, = connection.execute("SELECT value FROM prepared WHERE slot=1").fetchone()
        changed = connection.execute("UPDATE visible SET marker=1,value=? WHERE slot=1 AND marker=0", (prepared,))
        assert changed.rowcount == 1
        connection.execute("INSERT INTO commits VALUES (1,?)", (prepared,))
        connection.execute("COMMIT")
    os._exit(40 + cut)


def read(path):
    """Reopen read-only and compare durable row, log and isolated prepared-value control."""
    with sqlite3.connect(path.as_uri() + "?mode=ro", uri=True) as connection:
        connection.execute("BEGIN")
        visible, = connection.execute("SELECT marker,value FROM visible").fetchall()
        tentative = connection.execute("SELECT value FROM prepared").fetchone()
        log = connection.execute("SELECT sequence,value FROM commits ORDER BY sequence").fetchall()
        recovered_direct = visible[1]
        recovered_log = log[-1][1]
        recovered_control = tentative[0] if tentative else recovered_direct
        return {"visible": visible, "prepared": tentative, "commits": log,
                "recovered": {"reference": recovered_direct, "committed_log": recovered_log,
                              "prepared_only": recovered_control},
                "integrity": connection.execute("PRAGMA quick_check").fetchone()[0]}


if __name__ == "__main__":
    args = sys.argv[1:]
    path = Path(args[1]).resolve()
    if args[0] == "write":
        write(path, *map(int, args[2:]))
    elif args[0] == "read":
        print(json.dumps(read(path), sort_keys=True))
    else:
        raise SystemExit("expected read or write")
