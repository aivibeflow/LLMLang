"""Replay all staging-write interruptions and validate historical schema correspondence."""

import argparse
import gzip
from hashlib import sha256
import json
from pathlib import Path
import platform
import random
import sqlite3
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
WORKER = HERE / "migrate.py"
T14 = HERE.parent / "T14-POLICY-CUTOVER-01"
MODES = ("normal", "before_switch_commit", "after_switch_commit", "current_policy_only", "lost_original_tag",
         "rewrite_journal", "mixed_activation")


def digest(data):
    """Identify the source and exact archived native observation bytes."""
    return sha256(data).hexdigest()


def policies():
    """Decode the original T14 native price streams as an independent historical oracle."""
    source = json.loads((T14 / "evidence.json").read_bytes())
    observed = {}
    for policy in (1, 2):
        path = T14 / f"generated/policy-{policy}.words.gz"
        raw = gzip.decompress(path.read_bytes())
        assert digest(raw) == source["result_sha256"][str(policy)]
        observed[policy] = raw
    return observed


def original(amounts, size):
    """Create a frozen mixed old-format image with multi-line and equal-price different-policy rows."""
    orders = []
    sample = [(1, ((1, 606, 2),), 0, 1), (2, ((1, 606, 2),), 0, 2),
              (3, ((1, 606, 2),), 1, 1), (9, ((1, 606, 2),), 1, 2),
              (4, ((2, 250, 1), (1, 606, 1), (2, 250, 2)), 0, 1),
              (5, ((3, 0, 4),), 1, 2), (6, ((4, 2000, 20),), 1, 2)]
    sample.extend((ident, ((2, 250, 1), (1, 606, 1)), ident % 2, 1 + ident % 2) for ident in
                  (7, 8, 10, 11, 12, 13, 14, 15, 16))
    for index, (order, basket, member, policy) in enumerate(sample[:size]):
        gross = sum(unit * count for _, unit, count in basket)
        rebate, = struct.unpack_from(">q", amounts[policy], 8 * (2 * gross + member))
        phase = ("Held", "Shipped", "Expired", "Cancelled")[index % 4]
        deadline = 25 + index if phase == "Held" else 5 + index
        orders.append((order, json.dumps(basket), member, policy, gross - rebate, phase, deadline))
    return orders


def create(path, orders, original_orders, shuffle_seed):
    """Create a real WAL database with a deterministic source-row insertion permutation."""
    rows = list(orders)
    random.Random(shuffle_seed).shuffle(rows)
    with sqlite3.connect(path, isolation_level=None) as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        db.executescript("""CREATE TABLE generation(id INTEGER PRIMARY KEY, active TEXT NOT NULL, paused INTEGER NOT NULL);
          INSERT INTO generation VALUES(1,'A',0);
          CREATE TABLE old_orders(id INTEGER UNIQUE NOT NULL, basket TEXT NOT NULL, member INTEGER NOT NULL,
              policy INTEGER NOT NULL, net INTEGER NOT NULL, phase TEXT NOT NULL, deadline INTEGER);
          CREATE TABLE clock(tick INTEGER NOT NULL);
          INSERT INTO clock VALUES(20);
          CREATE TABLE stock(id INTEGER PRIMARY KEY, available INTEGER NOT NULL, held INTEGER NOT NULL, shipped INTEGER NOT NULL);
          CREATE TABLE journal(id INTEGER PRIMARY KEY, payload TEXT NOT NULL, reply TEXT NOT NULL);
          CREATE TABLE events(id INTEGER PRIMARY KEY, tick INTEGER NOT NULL, order_id INTEGER NOT NULL);
          INSERT INTO journal VALUES(16,'[0,15,20]','[3,0]');""")
        db.executemany("INSERT INTO old_orders VALUES(?,?,?,?,?,?,?)", rows)
        stock = {item: [0, 0] for item in range(1, 5)}
        for _, basket, _, _, _, phase, _ in original_orders:
            if phase in ("Held", "Shipped"):
                for item, _, quantity in json.loads(basket):
                    stock[item][phase == "Shipped"] += quantity
        assert all(sum(used) <= 20 for used in stock.values())
        db.executemany("INSERT INTO stock VALUES(?,?,?,?)", ((item, 20 - sum(counts), *counts) for item, counts in stock.items()))
        db.executemany("INSERT INTO journal VALUES(?,?,?)",
                       ((order, json.dumps([0, order, basket]), json.dumps([1, net]))
                        for order, basket, _, _, net, _, _ in original_orders if order != 16))
        expired = sorted((deadline, order) for order, _, _, _, _, phase, deadline in original_orders if phase == "Expired")
        db.executemany("INSERT INTO events VALUES(?,?,?)",
                       ((index, tick, order) for index, (tick, order) in enumerate(expired, 1)))
        db.execute("UPDATE generation SET paused=1")
    return [row[0] for row in rows]


def read(path):
    """Open an independent reader that reconstructs the public net view from either generation."""
    with sqlite3.connect(path) as db:
        active, paused = db.execute("SELECT active,paused FROM generation WHERE id=1").fetchone()
        available = db.execute("SELECT 1 FROM sqlite_master WHERE name='new_orders'").fetchone() is not None
        preserved = {name: list(db.execute(f"SELECT * FROM {name} ORDER BY 1")) for name in ("clock", "journal", "stock", "events")}
        source = list(db.execute("SELECT * FROM old_orders ORDER BY id"))
        converted = list(db.execute("SELECT * FROM new_orders ORDER BY id")) if available else []
        live = source if active == "A" else [(order, basket, member, policy, gross - rebate, phase, deadline)
                                             for order, basket, member, policy, gross, rebate, phase, deadline in converted]
    return {"active": active, "paused": paused, "new_table": available, "source": source,
            "live": live, "new_orders": converted, "other": preserved}


def attempt(path, mode):
    """Run the selected attempt in a fresh subprocess and verify its exact exit behavior."""
    interrupted = mode.startswith("row-") or mode in ("before_switch_commit", "after_switch_commit")
    expected = 50 if mode == "after_switch_commit" else 49 if interrupted else 0
    process = subprocess.run([sys.executable, "-B", WORKER, path, mode], capture_output=True, text=True, timeout=20)
    assert process.returncode == expected and not process.stderr, (process.returncode, process.stderr)
    return json.loads(process.stdout) if process.stdout else None


def inspect(prior, after, amounts):
    """Check exact source preservation, public history equality and B's row-level original policy."""
    faults = []
    if after["source"] != prior["source"]:
        faults.append("changed_source")
    if after["live"] != prior["live"]:
        faults.append("changed_public_history")
    if after["other"] != prior["other"]:
        faults.append("changed_unrelated_records")
    if after["active"] == "B":
        wanted = []
        for order, basket, member, policy, _, phase, expiry in prior["source"]:
            gross = sum(unit * count for _, unit, count in json.loads(basket))
            rebate, = struct.unpack_from(">q", amounts[policy], 8 * (2 * gross + member))
            wanted.append((order, basket, member, policy, gross, rebate, phase, expiry))
        if wanted != after["new_orders"]:
            faults.append("wrong_decomposition")
    elif after["new_table"]:
        faults.append("visible_partial_staging")
    return faults


def resume_empty(path, amounts):
    """Resume one fresh policy-2 order on the migrated empty image."""
    gross, member, order, request = 1212, 0, 1, 1
    rebate, = struct.unpack_from(">q", amounts[2], gross * 16)
    basket = json.dumps(((1, 606, 2),))
    with sqlite3.connect(path, isolation_level=None) as db:
        db.execute("BEGIN IMMEDIATE")
        assert db.execute("SELECT active,paused FROM generation WHERE id=1").fetchone() == ("B", 1)
        assert db.execute("UPDATE stock SET available=available-2,held=held+2 WHERE id=1 AND available>=2").rowcount == 1
        db.execute("INSERT INTO new_orders VALUES(?,?,?,?,?,?,'Held',25)", (order, basket, member, 2, gross, rebate))
        db.execute("INSERT INTO journal VALUES(?,?,?)", (request, json.dumps([0, order, basket]), json.dumps([1, gross - rebate])))
        db.execute("UPDATE generation SET paused=0 WHERE id=1")
        db.commit()
    done = read(path)
    assert done["active"] == "B" and not done["paused"] and done["live"] == [(1, basket, 0, 2, 1212, "Held", 25)]
    assert done["other"]["journal"][-1] == (16, "[0,15,20]", "[3,0]")
    return done


def exercise(path, rows, seed, mode, amounts):
    """Reopen twice after the interruption and test retry when a complete generation is present."""
    insertion = create(path, rows, original(amounts, len(rows)), seed)
    prior = read(path)
    returned = attempt(path, mode)
    after = read(path)
    assert after == read(path)
    faults = inspect(prior, after, amounts)
    if mode == "current_policy_only":
        assert returned == ["Invalid", 1] and after == prior
    elif mode in ("invalid", "invalid_tag_only"):
        order = 2 if mode == "invalid" else 9
        assert returned == ["Invalid", order] and after == prior
    elif mode == "normal" or mode == "after_switch_commit":
        assert not faults and after["active"] == "B"
        assert attempt(path, "normal") == ["Ready", "existing"] and read(path) == after
    elif mode.startswith("row-") or mode == "before_switch_commit":
        assert after == prior and not faults
        assert attempt(path, "normal") == ["Ready", "activated"]
        completion = read(path)
        assert completion["active"] == "B" and not inspect(prior, completion, amounts)
    else:
        assert after["active"] == "B" and faults
    result = {"mode": mode, "row_order": insertion, "response": returned, "faults": faults,
              "before": prior, "reopened": after}
    if mode == "normal" and not rows:
        result["fresh_resume"] = resume_empty(path, amounts)
    return result


def main():
    """Check every staged write on three row orders with mixed-policy and validation controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    amounts = policies()
    rows = original(amounts, 16)
    all_modes = (*MODES, *(f"row-{n}" for n in range(17)))
    trials = [(rows, seed, mode) for seed in (1, 7, 27) for mode in all_modes]
    damaged = [(a, b, c, 99 if a == 9 else d, e + (a == 2), f, g) for a, b, c, d, e, f, g in rows]
    unknown = [(a, b, c, 99 if a == 9 else d, e, f, g) for a, b, c, d, e, f, g in rows]
    trials.extend((data, seed, mode) for data, mode in ((damaged, "invalid"), (unknown, "invalid_tag_only")) for seed in (1, 7, 27))
    trials.extend((original(amounts, 0), 1, mode) for mode in ("normal", "row-0", "after_switch_commit"))
    with TemporaryDirectory(prefix="llmlang-t28-") as folder:
        produced = [exercise(Path(folder) / f"{number}.sqlite", entries, seed, mode, amounts)
                    for number, (entries, seed, mode) in enumerate(trials, 1)]
    raw = ("\n".join(json.dumps(row, sort_keys=True, separators=(",", ":")) for row in produced) + "\n").encode()
    if args.generated:
        args.generated.mkdir()
        (args.generated / "migration.jsonl.gz").write_bytes(gzip.compress(raw, mtime=0))
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version, "row_shuffle_seeds": (1, 7, 27),
                      "trials": len(produced), "interrupted_trials": sum(row["response"] is None for row in produced),
                      "observations_sha256": digest(raw), "fresh_resume": next(row["fresh_resume"] for row in produced if "fresh_resume" in row),
                      "selected_observations": [
                          {"mode": row["mode"], "active": row["reopened"]["active"], "response": row["response"], "faults": row["faults"]}
                          for row in produced],
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), WORKER, T14 / "evidence.json", T14 / "generated/policy-1.words.gz",
                          T14 / "generated/policy-2.words.gz", ROOT / "agent-test-tasks/examples/T28-historical-migration.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
