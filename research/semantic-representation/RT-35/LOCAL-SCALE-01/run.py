#!/usr/bin/env python3
"""Compare suggestion coverage with exact finite decisions in local catalogs."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
from random import Random
import re
import sqlite3
from tempfile import TemporaryDirectory
from time import perf_counter_ns

BASELINE = "73db69d38f43ec342faae6b90ad8c3105b909376"
SIZES = (64, 512, 4096)
TENANTS = ("amber", "violet")
CHANNELS = ("text", "structured", "union")
CUTOFFS = (1, 3, 8)
SAMPLES = 7
SEED = 2168
DOMAIN = (-2, -1, 0, 1, 2, 3)
# These held-out families and query phrases were fixed before measuring SQLite.
QUERIES = (
    ("parity", "parity even zero remainder", "divisible by two without remainder", (1, 0, 1, 0, 1, 0)),
    ("ceiling", "cap ceiling upper bound", "prevent values exceeding one", (-2, -1, 0, 1, 1, 1)),
    ("wrap", "wrap residue modulo three", "cyclic slot in period three", (1, 2, 0, 1, 2, 0)),
    ("mirror", "mirror negate signed integer", "additive inverse across origin", (2, 1, 0, -1, -2, -3)),
    ("missing", "cube third power", "multiply value by its square", (-8, -1, 0, 1, 8, 27)),
)
SCHEMA = """
CREATE TABLE source(
  id INTEGER PRIMARY KEY, artifact TEXT UNIQUE, tag TEXT, description TEXT,
  body TEXT NOT NULL, receipt INTEGER NOT NULL CHECK (receipt IN (0,1))
);
CREATE TABLE head(root TEXT NOT NULL);
CREATE INDEX source_tag ON source(tag, id);
CREATE VIRTUAL TABLE search USING fts5(description, tokenize='unicode61');
"""


def digest(value):
    """Identify a fixed JSON value by a canonical fixture digest."""
    return sha256(json.dumps(value, separators=(",", ":")).encode()).hexdigest()


def catalog(owner, size):
    """Materialize exact vectors with intentionally imperfect descriptions."""
    shapes = (
        [int(value % 2 == 0) for value in DOMAIN],
        [min(value, 1) for value in DOMAIN],
        [value % 3 for value in DOMAIN],
        [-value for value in DOMAIN],
    )
    rows, compatible, unknown = [], {}, {}
    for position, ((family, literal, paraphrase, _), body) in enumerate(zip(QUERIES[:4], shapes, strict=True)):
        made = []
        for code, tag, text in (("match", family, literal), ("alternative", "general", paraphrase)):
            variant = (body if family in ("ceiling", "wrap") or code == "match"
                       else [value + 4 for value in body])
            artifact = digest([owner, family, code, variant])
            receipt = int(family != "wrap" or code == "match")
            rows.append((len(rows) + 1, artifact, tag, text, json.dumps(variant), receipt))
            made.append(artifact)
        compatible[family] = set(made if family == "ceiling" else made[:1])
        unknown[family] = {made[1]} if family == "wrap" else set()
        for j in range(4):
            variant = [value + j + 1 for value in body]
            # Use the literal terms frequently enough to displace at least one
            # known candidate from a small top-k without putting the oracle in SQL.
            text = f"{literal} {literal}" if j < 2 else f"{paraphrase} {family} extra"
            artifact = digest([owner, position, j, variant])
            rows.append((len(rows) + 1, artifact, family, text, json.dumps(variant), 1))
    while len(rows) < size:
        i = len(rows) + 100
        family, literal, paraphrase, _ = QUERIES[i % len(QUERIES)]
        body = [i + n for n in DOMAIN]
        text = (f"{literal} irrelevant document {i}" if i % 13 == 0
                else f"document {i} for unrelated operation")
        artifact = digest([owner, i, body])
        rows.append((len(rows) + 1, artifact, "unrelated", text, json.dumps(body), 1))
    return rows, compatible, unknown


def connect(path, rows):
    """Initialize an independent SQLite catalog and its derived text table."""
    db = sqlite3.connect(path)
    assert db.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
    db.executescript(SCHEMA)
    root = digest(rows)
    with db:
        db.executemany("INSERT INTO source VALUES (?,?,?,?,?,?)", rows)
        db.executemany("INSERT INTO search(rowid,description) VALUES (?,?)",
                       [(row[0], row[3]) for row in rows])
        db.execute("INSERT INTO head VALUES (?)", (root,))
    return db, root


def decision(rows, expected):
    """Check exact finite values and retain all compatible and pending hashes."""
    compatible = set()
    unresolved = set()
    for artifact, body, receipt in rows:
        if tuple(json.loads(body)) == expected:
            (compatible if receipt else unresolved).add(artifact)
    if len(compatible) > 1:
        status = "ambiguous"
    elif unresolved:
        status = "pending"
    else:
        status = "bound" if compatible else "no-match"
    return status, sorted(compatible), sorted(unresolved)


def find(db, root, channel, family, text, cutoff):
    """Refuse the wrong generation, then query the selected discovery route."""
    if db.execute("SELECT root FROM head").fetchone() != (root,):
        raise ValueError("stale generation")
    if channel == "exact":
        return list(db.execute("SELECT artifact,body,receipt FROM source"))
    if channel == "structured":
        return list(db.execute("SELECT artifact,body,receipt FROM source WHERE tag=? ORDER BY id LIMIT ?",
                               (family, cutoff)))
    match = " OR ".join(re.findall(r"[a-z]+", text.lower()))
    ranked = db.execute("""
        SELECT source.artifact, source.body, source.receipt
          FROM search JOIN source ON source.id=search.rowid
          WHERE search MATCH ? ORDER BY bm25(search), source.id LIMIT ?
    """, (match, cutoff)).fetchall()
    if channel == "text":
        return ranked
    structured = find(db, root, "structured", family, text, cutoff)
    merged = {}
    for i in range(cutoff):
        for rows in (ranked, structured):
            if i < len(rows):
                row = rows[i]
                merged.setdefault(row[0], row)
    return list(merged.values())[:cutoff]


def query(db, root, family, text, expected, channel, cutoff):
    """Time the full retrieval and local exact decision path together."""
    start = perf_counter_ns()
    rows = find(db, root, channel, family, text, cutoff)
    status, compatible, unknown = decision(rows, expected)
    elapsed = perf_counter_ns() - start
    return {"ns": elapsed, "status": status, "compatible": compatible,
            "unknown": unknown, "selected": [row[0] for row in rows] if channel != "exact" else []}


def run_queries(db, root, own, compatible, unknown, random):
    """Compare all search paths against hand-specified family membership."""
    keys = list(product(range(len(QUERIES)), (1, 2), product(CHANNELS, CUTOFFS)))
    keys.extend(product(range(len(QUERIES)), (1, 2), (("exact", 0),)))
    evidence = {}
    for _ in range(SAMPLES):
        random.shuffle(keys)
        for index, wording, (channel, cutoff) in keys:
            family, literal, paraphrase, expected = QUERIES[index]
            sample = query(db, root, family, (literal, paraphrase)[wording - 1], expected, channel, cutoff)
            assert set(sample["selected"]) <= own, sample
            key = f"{family}/{wording}/{channel}/{cutoff}"
            row = evidence.setdefault(key, {name: value for name, value in sample.items() if name != "ns"}
                                      | {"samples_ns": []})
            assert all(row[name] == sample[name] for name in sample if name != "ns"), key
            row["samples_ns"].append(sample["ns"])
    for index, (family, _, _, _) in enumerate(QUERIES):
        status = ("bound", "ambiguous", "pending", "bound", "no-match")[index]
        for wording in (1, 2):
            exact = evidence[f"{family}/{wording}/exact/0"]
            assert exact["status"] == status, exact
            assert set(exact["compatible"]) == compatible.get(family, set()), exact
            assert set(exact["unknown"]) == unknown.get(family, set()), exact
    return evidence


def indexes(db):
    """Read exact stored projection entries for validation after the transaction."""
    return db.execute("SELECT rowid,description FROM search ORDER BY rowid").fetchall()


def update(db, rows, method, i):
    """Measure one source edit and atomic publication of its derived generation."""
    row = rows[0]
    description = f"{row[3]} maintenance version {i}"
    next_row = (*row[:3], description, *row[4:])
    candidate = [next_row, *rows[1:]]
    root = digest(candidate)
    wanted = [(each[0], each[3]) for each in candidate]
    start = perf_counter_ns()
    with db:
        db.execute("UPDATE source SET description=? WHERE id=?", (description, row[0]))
        if method == "delta":
            db.execute("UPDATE search SET description=? WHERE rowid=?", (description, row[0]))
        else:
            db.execute("DELETE FROM search")
            db.executemany("INSERT INTO search(rowid,description) VALUES (?,?)", wanted)
        assert indexes(db) == wanted
        db.execute("UPDATE head SET root=?", (root,))
    elapsed = perf_counter_ns() - start
    with db:
        db.execute("INSERT INTO search(search) VALUES ('integrity-check')")
    assert (row[0],) in db.execute("SELECT rowid FROM search WHERE search MATCH 'maintenance'").fetchall()
    return root, {"ns": elapsed, "projection_rows_checked": len(wanted),
                  "derived_rows_written": 1 if method == "delta" else len(wanted),
                  "derived_rows_removed": 0 if method == "delta" else len(wanted)}


def check_stale(db, old_root, new_root):
    """Keep stale generation refusal distinct from a valid empty result."""
    assert db.execute("SELECT root FROM head").fetchone() == (new_root,)
    try:
        find(db, old_root, "text", "parity", "parity", 3)
    except ValueError as error:
        assert str(error) == "stale generation", error
    else:
        raise AssertionError("stale root was admitted")


def run(root):
    """Repeat queries and interleave update routes across sizes and catalogs."""
    random = Random(SEED)
    results = []
    for size, tenant in product(SIZES, TENANTS):
        rows, compatible, unknown = catalog(tenant, size)
        db, pinned = connect(root / f"{size}-{tenant}.sqlite", rows)
        own = {row[1] for row in rows}
        other = TENANTS[1 - TENANTS.index(tenant)]
        foreign_rows, _, _ = catalog(other, size)
        assert own.isdisjoint(row[1] for row in foreign_rows)
        check_stale(db, digest(foreign_rows), pinned)
        queries = run_queries(db, pinned, own, compatible, unknown, random)
        observations = []
        for i in range(SAMPLES):
            routes = ["full", "delta"]
            random.shuffle(routes)
            result = {}
            for method in routes:
                # Setup is outside the measured update.
                path = root / f"update-{size}-{tenant}-{i}-{method}.sqlite"
                updater, initial = connect(path, rows)
                final, result[method] = update(updater, rows, method, i)
                check_stale(updater, initial, final)
                assert decision(find(updater, final, "exact", "parity", "parity", 0), QUERIES[0][3])[0] == "bound"
                result[method]["root"] = final
                updater.close()
            assert result["full"]["root"] == result["delta"]["root"]
            observations.append(result)
        results.append({"size": size, "tenant": tenant, "root": pinned, "queries": queries,
                        "updates": observations, "obsolete_root_refusals": 2 * SAMPLES, "foreign_root_refusals": 1})
        db.close()
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    options = parser.parse_args()
    with TemporaryDirectory(dir=options.scratch, prefix="llmlang-rt35-scale-") as scratch:
        results = run(Path(scratch))
    db = sqlite3.connect(":memory:")
    print(json.dumps({
        "schema": "llmlang-rt35-local-scale/1", "baseline": BASELINE, "seed": SEED,
        "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "host": {"system": platform.system(), "machine": platform.machine(), "kernel": platform.release(),
                 "python": platform.python_version(), "sqlite": db.execute("SELECT sqlite_source_id()").fetchone()[0]},
        "queries": QUERIES, "cutoffs": CUTOFFS, "samples_per_group": SAMPLES, "runs": results,
    }, indent=2))


if __name__ == "__main__":
    main()
