#!/usr/bin/env python3
"""Collect native SQLite scores; no in-run scoring oracle."""
import argparse
import json
import platform
import sqlite3
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--protocol", type=Path, default=Path(__file__).with_name("protocol.json"))
    args = parser.parse_args()
    protocol = json.loads(args.protocol.read_text(encoding="utf-8"))
    active = [("active", key, text) for key, text in protocol["active"]]
    query = " OR ".join(protocol["query"])
    attempts = []
    for case in protocol["cases"]:
        full = active + [("archive", key, text) for key, text in case["archive"]]
        for route, source in (("shared", full), ("dedicated", active)):
            for reverse in (False, True):
                with sqlite3.connect(":memory:") as db:
                    db.execute(
                        "CREATE VIRTUAL TABLE docs USING fts5("
                        "scope UNINDEXED, id UNINDEXED, body, tokenize='unicode61')"
                    )
                    db.executemany(
                        "INSERT INTO docs(scope, id, body) VALUES (?, ?, ?)",
                        reversed(source) if reverse else source,
                    )
                    rows = db.execute(
                        "SELECT id, bm25(docs) FROM docs WHERE docs MATCH ? "
                        "AND scope=? ORDER BY bm25(docs), id",
                        (query, "active"),
                    ).fetchall()
                    source_id = db.execute("SELECT sqlite_source_id()").fetchone()[0]
                attempts.append(dict(case=case["id"], route=route, reverse=reverse,
                                     rows=rows))
    evidence = {
        "study": protocol["study"],
        "registration": "88a7ecfac897d52c557baa1eb096260fbda69ae1",
        "python": platform.python_version(),
        "sqlite": sqlite3.sqlite_version,
        "sqlite_source_id": source_id,
        "attempts": attempts,
    }
    print(json.dumps(evidence, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
