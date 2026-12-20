"""Deliver real asyncio cancellations at SQLite ledger checkpoints under a controlled scheduler."""

import argparse
import asyncio
from collections import Counter
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy
import sqlite3
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T21 = HERE.parent / "T21-NESTED-TRANSACTIONS-01/run.py"
LEDGER = runpy.run_path(str(T21))
CHECKPOINTS = ("after_begin", "after_debit", "after_credit", "after_commit", "before_release")
VARIANTS = ("reference", "hidden_debit", "leaked_debit", "early_completion", "cancel_published")


def digest(raw):
    """Identify exact fixture inputs and JSON observation streams."""
    return sha256(raw).hexdigest()


def model(initial, transfer, requested):
    """Derive exact reachable checkpoints, outside reads and terminal effects from the cut."""
    src, dst, quantity = transfer
    fresh = list(initial)
    fresh[src] -= quantity
    fresh[dst] += quantity
    old, new = (initial, ()), (tuple(fresh), (transfer,))
    events = ["acquire", "begin"]
    checkpoints = []
    committed = False
    for name, effect in zip(CHECKPOINTS[:4], ("debit", "credit", "commit", None), strict=True):
        delivered = name in requested
        checkpoints.append((name, new if committed else old, delivered, True))
        if delivered and not committed:
            events.append("rollback")
            break
        if effect:
            events.append(effect)
        committed = committed or effect == "commit"
    checkpoints.append(("before_release", new if committed else old, "before_release" in requested, True))
    events.extend(("release", "complete"))
    return {"events": events, "checkpoints": checkpoints, "terminal": "Completed(OK)" if committed else "Cancelled",
            "outside": new if committed else old, "lease_held": False, "depth": 0}


async def transfer_task(owner, lock, transfer, rendezvous, events, variant):
    """Run one actual cancellable coroutine and preserve cleanup even if cancelled again."""
    acquired = False
    published = False
    cancelled_after_publish = False

    async def checkpoint(name):
        """Release control to the scheduler through a single awaiting future."""
        ready = asyncio.get_running_loop().create_future()
        rendezvous.put_nowait((name, ready))
        await ready

    try:
        await lock.acquire()
        acquired = True
        events.append("acquire")
        owner.execute("BEGIN IMMEDIATE")
        events.append("begin")
        await checkpoint("after_begin")
        source, target, quantity = transfer
        owner.execute("UPDATE accounts SET count=count-? WHERE id=?", (quantity, source))
        events.append("debit")
        if variant == "leaked_debit":
            owner.commit()
            owner.execute("BEGIN IMMEDIATE")
        if variant != "hidden_debit":
            await checkpoint("after_debit")
        owner.execute("UPDATE accounts SET count=count+? WHERE id=?", (quantity, target))
        LEDGER["append"](owner, transfer)
        events.append("credit")
        await checkpoint("after_credit")
        owner.commit()
        published = True
        events.append("commit")
        await checkpoint("after_commit")
    except asyncio.CancelledError:
        if owner.in_transaction:
            owner.rollback()
            events.append("rollback")
        cancelled_after_publish = published

    if variant == "early_completion":
        events.append("complete")
    try:
        await checkpoint("before_release")
    except asyncio.CancelledError:
        pass
    if acquired:
        lock.release()
        events.append("release")
    if variant != "early_completion":
        events.append("complete")
    return "Completed(OK)" if published and not (variant == "cancel_published" and cancelled_after_publish) else "Cancelled"


async def drive(owner, outside, initial, transfer, requested, variant):
    """Schedule observable checkpoints and issue actual cancellation to the suspended task."""
    owner.execute("DELETE FROM transfers")
    owner.executemany("UPDATE accounts SET count=? WHERE id=?", ((amount, index) for index, amount in enumerate(initial)))
    events, observations = [], []
    queue = asyncio.Queue()
    lease = asyncio.Lock()
    task = asyncio.create_task(transfer_task(owner, lease, transfer, queue, events, variant))
    async with asyncio.timeout(2):
        try:
            while not task.done():
                waiting = asyncio.create_task(queue.get())
                done, _ = await asyncio.wait({task, waiting}, return_when=asyncio.FIRST_COMPLETED)
                if waiting not in done:
                    waiting.cancel()
                    await asyncio.gather(waiting, return_exceptions=True)
                    break
                name, ready = waiting.result()
                cut = LEDGER["read_visible"](outside)
                deliver = name in requested
                observations.append((name, cut, deliver, lease.locked()))
                if deliver:
                    assert task.cancel()
                else:
                    ready.set_result(None)
            terminal = await task
        finally:
            if owner.in_transaction:
                owner.rollback()
                raise AssertionError("unclosed owner transaction")
    return {"events": events, "checkpoints": observations, "terminal": terminal, "outside": LEDGER["read_visible"](outside),
            "lease_held": lease.locked(), "depth": int(owner.in_transaction)}


async def run_all(path):
    """Run every request subset for each representative bounded transfer and compare results."""
    fixtures = (((8, 0, 0), (0, 1, 5)), ((1, 2, 1), (0, 2, 1)),
                ((0, 20, 20), (1, 0, 20)), ((20, 20, 20), (2, 1, 7)))
    subsets = [tuple(stage for stage, enabled in zip(CHECKPOINTS, mask, strict=True) if enabled)
               for mask in product((False, True), repeat=len(CHECKPOINTS))]
    results, first, streams = {}, {}, {}
    with sqlite3.connect(path, isolation_level=None) as owner, sqlite3.connect(path, isolation_level=None) as outside:
        assert owner.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        owner.executescript("""CREATE TABLE accounts(id INTEGER PRIMARY KEY, count INTEGER NOT NULL CHECK(count>=0));
            INSERT INTO accounts VALUES (0,0),(1,0),(2,0);
            CREATE TABLE transfers(seq INTEGER PRIMARY KEY, source INTEGER NOT NULL, target INTEGER NOT NULL,
            quantity INTEGER NOT NULL CHECK(quantity BETWEEN 1 AND 20));""")
        for variant in VARIANTS:
            observations = []
            counters = Counter()
            for (initial, transfer), requested in product(fixtures, subsets):
                actual = await drive(owner, outside, initial, transfer, requested, variant)
                expected = model(initial, transfer, requested)
                fields = [key for key in expected if expected[key] != actual[key]]
                if fields:
                    counters.update(["divergent", *fields])
                    first.setdefault(variant, {"initial": initial, "transfer": transfer, "requested": requested,
                                               "observed": actual, "expected": expected})
                assert not actual["lease_held"] and not actual["depth"]
                counters.update(runs=1, reader_observations=len(actual["checkpoints"]),
                                delivered=sum(row[2] for row in actual["checkpoints"]))
                counters[actual["terminal"]] += 1
                observations.append(json.dumps((initial, transfer, requested, actual), separators=(",", ":")))
            raw = ("\n".join(observations) + "\n").encode()
            results[variant] = dict(counters) | {"sha256": digest(raw)}
            streams[variant] = raw
    assert set(first) == set(VARIANTS[1:])
    return results, first, streams


def main():
    """Retain scheduler observations and independent cancellation witnesses."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t22-") as folder:
        results, controls, data = asyncio.run(run_all(Path(folder) / "ledger.sqlite"))
    if args.generated:
        args.generated.mkdir()
        for variant, raw in data.items():
            (args.generated / f"{variant}.jsonl.gz").write_bytes(gzip.compress(raw, mtime=0))
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
                      "checkpoint_order": CHECKPOINTS, "results": results, "first_divergence": controls,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), T21, ROOT / "agent-test-tasks/examples/T22-asynchronous-cancellation.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
