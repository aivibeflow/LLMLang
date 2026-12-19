"""Calibrate T14 policy updates, atomic migration and preservation of historical order data."""

import argparse
import ctypes
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import runpy
import sqlite3
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T05 = HERE.parent / "T05-T06-PROVIDER-REPLAY-01/run.py"
T12 = HERE.parent / "T12-DURABLE-EXPIRY-01/run.py"
PRICE = runpy.run_path(str(T05))
DURABLE = runpy.run_path(str(T12))
LEDGER = DURABLE["WORKER"]
SQL = runpy.run_path(str(LEDGER))
WORKER = HERE / "migrate.py"
MIGRATION_EXIT = runpy.run_path(str(WORKER))["MIGRATION_EXIT"]
PIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
NEW_SOURCE = """{
    if member == false {
        if gross >= 1500 { return 150; }
        return 0;
    }
    if gross >= 3000 { return 250; }
    let offer = gross / 12;
    if gross >= 1500 { if offer < 150 { return 150; } }
    return offer;
}"""
NEW_CONTRACT = tuple(re.sub(r"\b(100|1000|1212)\b", lambda m: {"100": "150", "1000": "1500", "1212": "1800"}[m[0]],
                            clause) for clause in PRICE["EXACT"])


def digest(data):
    """Identify immutable code, observed results or a durable fixture."""
    return sha256(data).hexdigest()


def expected(gross, member, active):
    """Independently compute each published pricing rule over the complete gross input domain."""
    threshold, amount = (1000, 100) if active == 1 else (1500, 150)
    return max(amount if gross >= threshold else 0, min(gross // 12, 250) if member else 0)


def newer(client, older_pins):
    """Verify and publish policy 2 and a caller whose contract selects its exact binding."""
    work = client.call("create_package", {"name": "pricing", "language_version": PRICE["VERSION"]})
    provider = PRICE["change"](client, work, "pricing-policy-2", [PRICE["edition"]("2"),
        *PRICE["declaration"]("pricing", "rebate", PRICE["REBATE_SIGNATURE"], NEW_SOURCE, PRICE["REBATE_DOMAIN"], NEW_CONTRACT)])
    first = client.call("commit_workspace", PRICE["scope"](provider))
    caller = client.call("create_package", {"name": "checkout", "language_version": PRICE["VERSION"]})
    _, signature, pre, body = PRICE["CONSUMERS"]["checkout"]
    subs = {"gross": "(unit * quantity)", "result": "(unit * quantity - result)"}
    guarantees = tuple(re.sub(r"\b(gross|result)\b", lambda item: subs[item[0]], rule) for rule in NEW_CONTRACT)

    def ops(pins):
        """Use a versioned package dependency and the explicit checked function and contract IDs."""
        return [PRICE["edition"]("2"), PRICE["select"]("2"), *PRICE["declaration"](
            "checkout", "quote", signature, PRICE["pinned_body"](body, pins), pre, guarantees)]

    stale = PRICE["change"](client, caller, "stale-policy-pins", ops(older_pins), succeeds=False)
    authored = PRICE["change"](client, caller, "new-policy-pins", ops(provider["identities"]))
    verified = PRICE["observe"](client, authored)
    assert verified["status"] == "VERIFIED"
    PRICE["check_call"](verified, authored["identities"]["function"], provider["identities"])
    return first, PRICE["commit"](client, authored, "2"), {"provider": provider["identities"],
            "checkout": authored["identities"], "call": verified["calls"], "stale_pin_refusal": stale["code"]}


def abi(client, package, name, optimize):
    """Load the exact C export from the selected host artifact, independently for both versions."""
    built = client.call("build_package", {"snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": optimize})
    actual = getattr(ctypes.CDLL(built["artifact"]), f"llmlang_c_{name}")
    actual.restype = ctypes.c_int64
    actual.argtypes = (ctypes.c_int64, ctypes.c_int64, ctypes.c_bool) if name == "checkout_quote" else (ctypes.c_int64, ctypes.c_bool)
    return actual


def observations(client, available):
    """Check all provider prices and the actual incremental or clean checkout binding."""
    streams = {}
    for optimize in (False, True):
        for i, (provider, checkout) in enumerate(available, 1):
            rebate = abi(client, provider, "pricing_rebate", optimize)
            values = []
            for gross in range(40001):
                for member in (False, True):
                    actual = rebate(gross, member)
                    assert actual == expected(gross, member, i), (i, gross, member, actual)
                    values.append(struct.pack(">q", actual))
            data = b"".join(values)
            if optimize:
                assert streams[i] == data
            else:
                streams[i] = data
            caller = abi(client, checkout, "checkout_quote", optimize)
            for unit, quantity, member in ((606, 2, False), (250, 6, False), (606, 2, True), (1500, 1, True)):
                gross = unit * quantity
                assert caller(unit, quantity, member) == gross - expected(gross, member, i)
    return streams, {i: abi(client, caller, "checkout_quote", True) for i, (_, caller) in enumerate(available, 1)}


def lifecycle(db, functions):
    """Replay immutable old replies and apply fresh prices only after active-generation selection."""
    meta = runpy.run_path(str(WORKER))["active_state"](db)
    assert meta["consistent"] and meta["active"] == 2 and not meta["paused"]
    old = DURABLE["frozen"](SQL["read"](db))
    saved = {}
    for key, payload, _ in old["journal"]:
        recorded, reply = db.execute("SELECT payload,reply FROM journal WHERE id=?", (key,)).fetchone()
        assert json.loads(recorded) == payload
        saved[key] = json.loads(reply)
    assert saved == {1: [1, 1112], 2: [3, 0]}
    choose = functions[meta["active"]]
    second, third = choose(606, 2, False), choose(250, 6, False)
    assert (second, third) == (1212, 1350)
    db.execute("BEGIN IMMEDIATE")
    db.execute("UPDATE clock SET tick=2")
    db.execute("UPDATE orders SET value=?,deadline=7,policy=2 WHERE id=2", (json.dumps([1, 1, 2, 0, second]),))
    db.execute("UPDATE stock SET available=available-2, held=held+2 WHERE product=1")
    db.execute("INSERT INTO journal VALUES(?,?,?)", (3, json.dumps([0, 2, 1, 2, 0]), json.dumps([1, second])))
    db.commit()
    db.execute("BEGIN IMMEDIATE")
    expired = [(identifier, raw) for identifier, raw in
               db.execute("SELECT id,value FROM orders WHERE deadline<=? ORDER BY id", (6,))
               if json.loads(raw)[0] == 1]
    assert expired == [(1, json.dumps([1, 1, 2, 0, 1112], separators=(",", ":")))]
    for identifier, raw in expired:
        phase, item, quantity, member, net = json.loads(raw)
        assert phase == 1
        db.execute("UPDATE orders SET value=? WHERE id=?", (json.dumps([4, item, quantity, member, net]), identifier))
        db.execute("UPDATE stock SET available=available+?, held=held-? WHERE product=?", (quantity, quantity, item))
        db.execute("INSERT INTO events SELECT coalesce(max(seq),0)+1,6,? FROM events", (identifier,))
    db.execute("UPDATE clock SET tick=6")
    db.commit()
    db.execute("BEGIN IMMEDIATE")
    db.execute("INSERT INTO orders VALUES(?,?,?,?)", (3, json.dumps([1, 2, 6, 0, third]), 11, 2))
    db.execute("UPDATE stock SET available=available-6, held=held+6 WHERE product=2")
    db.execute("INSERT INTO journal VALUES(?,?,?)", (4, json.dumps([0, 3, 2, 6, 0]), json.dumps([1, third])))
    db.commit()
    final = DURABLE["frozen"](SQL["read"](db))
    assert final["stock"] == [2, 2, 0, 0, 6, 0] and final["deadlines"] == [6, 7, 11, 1]
    assert final["orders"] == [[4, 1, 2, 0, 1112], [1, 1, 2, 0, 1212], [1, 2, 6, 0, 1350], [4, 2, 1, 0, 250]]
    assert final["history"] == old["history"] + [[2, 6, 1]] and final["journal"][:2] == old["journal"]
    assert list(db.execute("SELECT id,policy FROM orders ORDER BY id")) == [(1, 1), (2, 2), (3, 2), (4, 1)]
    return {"historical_replies": saved, "fresh_quotes": [second, third], "expired": [row[0] for row in expired], "final": final}


def process(path, mode):
    """Exercise actual migration-process exit or reopen from a fresh observer."""
    trial = subprocess.run([sys.executable, "-B", WORKER, path, mode], capture_output=True, text=True, timeout=20)
    assert trial.returncode == MIGRATION_EXIT.get(mode, 0) and not trial.stderr, trial.stderr
    return json.loads(trial.stdout) if trial.stdout else None


def cutover(path, mode, functions):
    """Stage an observable pause, recover the committed generation and exercise fresh native prices."""
    historical = {"tick": 1, "stock": [2, 2, 0, 6, 0, 0], "orders": [[1, 1, 2, 0, 1112], [0, 0, 0, 0, 0]],
                  "deadlines": [6, None], "journal": [[1, [0, 1, 1, 2, 0], [1, 1112]],
                                                    [2, [0, 2, 1, 3, 0], [3, 0]]], "history": []}
    DURABLE["process"](path, "init", historical)
    with sqlite3.connect(path, isolation_level=None) as db:
        historical["orders"].append([4, 2, 1, 0, 250])
        historical["deadlines"].append(1)
        historical["history"].append([1, 1, 4])
        db.execute("INSERT INTO orders VALUES(?,?,?)", (4, json.dumps(historical["orders"][-1]), 1))
        db.execute("INSERT INTO events VALUES(?,?,?)", historical["history"][-1])
        db.executescript("""CREATE TABLE service(singleton INTEGER PRIMARY KEY CHECK(singleton=1),
          active INTEGER NOT NULL CHECK(active IN (1,2)), paused INTEGER NOT NULL CHECK(paused IN (0,1)), admitted INTEGER NOT NULL);
          INSERT INTO service VALUES(1,1,0,1);
          UPDATE service SET paused=1;""")
        assert process(path, "normal") == "drain-required"
        db.execute("UPDATE service SET admitted=0")
    process(path, mode)
    recovered = process(path, "inspect")
    assert recovered == process(path, "inspect")
    assert recovered["active"] == (1 if mode == "before_activate" else 2)
    assert recovered["consistent"] == (mode != "mixed_activation")
    with sqlite3.connect(path, isolation_level=None) as db:
        assert DURABLE["frozen"](SQL["read"](db)) == historical
        controls = {
            "retrospective_repricing": ("UPDATE orders SET value=? WHERE id=1", (json.dumps([1, 1, 2, 0, 1212]),)),
            "deadline_reset": ("UPDATE orders SET deadline=7 WHERE id=1", ()),
        }
        for statement, values in controls.values():
            db.execute("SAVEPOINT control")
            db.execute(statement, values)
            assert DURABLE["frozen"](SQL["read"](db)) != historical
            db.execute("ROLLBACK TO control")
            db.execute("RELEASE control")
        result = {"mode": mode, "recovered": recovered, "historical_preserved": True,
                  "historical_controls_detected": sorted(controls)}
        if not recovered["consistent"]:
            return result | {"resume": "refused-mixed-generation"}
        if recovered["active"] == 1:
            db.execute("UPDATE service SET paused=0")
            assert process(path, "inspect")["active"] == 1 and functions[1](606, 2, False) == 1112
            return result | {"resume": "old-policy"}
        assert process(path, "normal") == "already-active"
        assert process(path, "inspect") == recovered and DURABLE["frozen"](SQL["read"](db)) == historical
        db.execute("UPDATE service SET paused=0")
        lifecycle_result = lifecycle(db, functions)
        return result | {"resume": "new-policy", "example": lifecycle_result}


def main():
    """Compare clean and incremental native prices and both sides of activation."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    if args.generated:
        args.generated.mkdir()
    with TemporaryDirectory(prefix="llmlang-t14-") as folder:
        work = Path(folder)
        try:
            with PRICE["server"](args.server, work / "incremental") as client:
                original, pins = PRICE["provider"](client, "base")
                caller = PRICE["consumer"](client, "checkout", "1", pins)
                prior = PRICE["commit"](client, caller, "1")
                new, new_checkout, identities = newer(client, pins)
                available = [(original, prior), (new, new_checkout)]
                first, functions = observations(client, available)
                cutovers = [cutover(work / f"{mode}.sqlite", mode, functions)
                            for mode in ("before_activate", "after_activate", "normal", "mixed_activation")]
            with PRICE["server"](args.server, work / "clean") as client:
                imported = [[client.call("import_package", {"path": item["package_path"]}) for item in stages]
                            for stages in available]
                rebuilt, functions = observations(client, imported)
                assert first == rebuilt
                assert cutovers == [cutover(work / f"clean-{mode}.sqlite", mode, functions) for mode in
                                    ("before_activate", "after_activate", "normal", "mixed_activation")]
        finally:
            PRICE["shutdown_suite_daemons"]()
    if args.generated:
        for number, stream in first.items():
            (args.generated / f"policy-{number}.words.gz").write_bytes(gzip.compress(stream, mtime=0))
    print(json.dumps({"server_revision": PIN, "server_sha256": digest(args.server.read_bytes()),
                      "sqlite": sqlite3.sqlite_version, "python": platform.python_version(), "old_provider": pins,
                      "new": identities, "pricing_inputs_per_provider_and_build": 80002,
                      "direct_native_comparisons": 640016, "checkout_comparisons": 32, "python_hash_seed": os.getenv("PYTHONHASHSEED"),
                      "result_sha256": {i: digest(stream) for i, stream in first.items()}, "clean_matches_incremental": True,
                      "cutovers": cutovers, "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), WORKER, T05, T12, LEDGER, ROOT / "agent-test-tasks/examples/T14-rolling-policy-change.md")},
                     }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
