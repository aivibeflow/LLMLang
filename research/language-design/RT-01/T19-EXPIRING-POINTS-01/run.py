"""Compare count-based expiring points with a labeled-point oracle and native order transitions."""

import argparse
from collections import Counter
from dataclasses import dataclass, field
import gzip
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T11 = HERE.parent / "T11-EXPIRY-COMPOSITION-01/run.py"
TIMED = runpy.run_path(str(T11))
DOMAIN, STOCK, PRICE = TIMED["DOMAIN"], TIMED["STOCK"], TIMED["PRICE"]
TOTALS, EMPTY = TIMED["TOTALS"], TIMED["EMPTY"]
VARIANTS = ("reference", "restore_fresh_lot", "double_credit", "skip_on_retry")
INSUFFICIENT = (9, 0)


def digest(data):
    """Identify an immutable source or complete result stream."""
    return sha256(data).hexdigest()


def hold(order, points, quantity=1):
    """Carry an exact point request with the unmodified T08 order command."""
    return (*TIMED["reserve"](order)[:3], quantity, 0, points)


def finish(action, order):
    """Construct a cancellation or shipment without a new point request."""
    return (action, order, 0, 0, 0, 0)


def tasks():
    """Build finite public histories around lot and order deadlines, precedence and retries."""
    initial = (((1, 3, 5), (2, 4, 9)), ((9, 1, 5), (2, 3, 5), (4, 2, 9)),
               ((16, 1, 3),), ((14, 100, 1005), (3, 100, 1005), (7, 100, 1005), (1, 100, 1005)))
    matrix = []
    for lots, points, order_pair, mode, tick in product(initial[:3], (0, 1, 3, 5, 8, 400), ((1, 2), (2, 1)),
                                                       ("cancel", "ship", "advance", "retry", "conflict"), (2, 4, 5, 7, 9)):
        order, other = order_pair
        reservation = hold(order, points)
        action = {"cancel": (2, finish(1, order)), "ship": (2, finish(2, order)), "advance": (0, None),
                  "retry": (1, reservation), "conflict": (1, hold(order, (points + 1) % 401))}[mode]
        trace = ((2, 1, reservation), (tick, *action), (tick, 3, hold(other, 2, 1)),
                 (tick, 4, hold(order, 400, 3)), (max(tick, 7), 1, reservation), (9, 0, None), (9, 1, reservation))
        matrix.append((lots, trace))
    example = ((2, 1, hold(1, 5)), (5, 2, finish(1, 1)))
    retry = ((2, 1, hold(1, 5)), (7, 1, hold(1, 5)), (7, 1, hold(1, 5)))
    horizon = ((1000, 1, hold(1, 400)), (1000, 2, hold(2, 1)), (1000, 3, finish(2, 1)), (1000, 1, hold(1, 400)))
    matrix.extend(((initial[0], example), (initial[0], retry), (initial[-1], horizon)))
    assert len(matrix) == len(set(matrix))
    return matrix


def view(tick, events, reply, orders, stock, deadlines, counters, splits, journal):
    """Project complete observations in stable lot, order and request order."""
    return {"tick": tick, "events": tuple(events), "reply": reply, "orders": orders, "stock": stock,
            "deadlines": tuple(deadlines), "lots": tuple((lot, *values) for lot, values in sorted(counters.items())),
            "splits": tuple((order, tuple(sorted(split.items()))) for order, split in sorted(splits.items())),
            "journal": tuple((key, *value) for key, value in sorted(journal.items()))}


def oracle(lots, trace):
    """Track individually labeled points as available, held by an order, consumed or expired."""
    expiry = {lot: end for lot, _, end in lots}
    labels = {(lot, number): ("available", 0) for lot, count, _ in lots for number in range(count)}
    orders, deadlines, journal = (EMPTY, EMPTY), [None, None], {}
    result = []
    for tick, key, request in trace:
        events = tuple(index + 1 for index, value in enumerate(orders)
                       if value[0] == 1 and deadlines[index] <= tick)
        for point, (phase, owner) in labels.items():
            if (phase == "available" and expiry[point[0]] <= tick) or (phase == "held" and owner in events):
                labels[point] = ("expired" if expiry[point[0]] <= tick else "available", 0)
        orders = tuple((4, *row[1:]) if idx + 1 in events else row for idx, row in enumerate(orders))
        if request is None:
            reply = None
        elif key in journal:
            original, saved = journal[key]
            reply = saved if original == request else (8, 0)
        else:
            action, order, _, _, _, points = request
            reply, advanced = DOMAIN["step"](TOTALS, orders, request[:5])
            if reply[0] == 1:
                available = sorted((point for point, state in labels.items() if state[0] == "available"),
                                   key=lambda point: (expiry[point[0]], point))
                if len(available) < points:
                    reply = INSUFFICIENT
                    advanced = orders
                else:
                    deadlines[order - 1] = tick + 5
                    for point in available[:points]:
                        labels[point] = ("held", order)
            elif reply[0] in (4, 5):
                for point, state in labels.items():
                    if state == ("held", order):
                        phase = "consumed" if action == 2 else "expired" if expiry[point[0]] <= tick else "available"
                        labels[point] = (phase, 0)
            orders = advanced
            journal[key] = (request, reply)
        tallies = {lot: Counter() for lot in expiry}
        splits = {order: Counter() for order, row in enumerate(orders, 1) if row[0] == 1}
        for (lot, _), (phase, owner) in labels.items():
            tallies[lot][phase] += 1
            if phase == "held":
                splits[owner][lot] += 1
        counters = {lot: [counts[phase] for phase in ("available", "held", "consumed", "expired")]
                    for lot, counts in tallies.items()}
        result.append(view(tick, events, reply, orders, DOMAIN["derive_stock"](TOTALS, orders), deadlines,
                           counters, splits, journal))
    return result


@dataclass
class Points:
    """Counted fixture state in which each active reservation owns a fixed lot split."""

    initial: tuple
    order: object = field(default_factory=TIMED["State"])
    splits: dict = field(default_factory=dict)
    observations: list = field(default_factory=list)
    expiry: dict = field(init=False)
    counts: dict = field(init=False)

    def __post_init__(self):
        """Initialize available counts and immutable expiry metadata from the admitted lots."""
        self.expiry = {lot: end for lot, _, end in self.initial}
        self.counts = {lot: [points, 0, 0, 0] for lot, points, _ in self.initial}

    def expire(self, tick):
        """Expire only the currently available points."""
        for lot, end in self.expiry.items():
            if end <= tick:
                row = self.counts[lot]
                row[3] += row[0]
                row[0] = 0

    def reserve(self, order, points):
        """Debit available points by expiry and lot identity after a capacity check."""
        assert sum(row[0] for row in self.counts.values()) >= points
        split = self.splits[order] = {}
        for lot in sorted(self.expiry, key=lambda key: (self.expiry[key], key)):
            row = self.counts[lot]
            taken = min(row[0], points)
            if taken:
                row[0] -= taken
                row[1] += taken
                split[lot] = taken
                points -= taken
        assert points == 0

    def release(self, order, tick, ship, variant):
        """Move active held points to their original lot or terminal class exactly once."""
        for lot, points in self.splits.pop(order).items():
            self.counts[lot][1] -= points
            if ship:
                self.counts[lot][2] += points
                continue
            slot = 0 if self.expiry[lot] > tick else 3
            live = sorted(key for key, end in self.expiry.items() if end > tick)
            destination = live[0] if slot == 3 and live and variant == "restore_fresh_lot" else lot
            self.counts[destination][0 if destination != lot else slot] += points
            if variant == "double_credit":
                self.counts[destination][0 if destination != lot else slot] += points

    def observe(self, tick, events, reply, variant):
        """Check conservation and active ownership when observing the unmutated candidate."""
        if variant == "reference":
            for lot, original, expires in self.initial:
                row = self.counts[lot]
                assert sum(row) == original and min(row) >= 0
                assert row[1] == sum(split.get(lot, 0) for split in self.splits.values())
                assert row[0] == 0 or expires > tick
            assert set(self.splits) == {order for order, row in enumerate(self.order.orders, 1) if row[0] == 1}
        self.observations.append(view(tick, events, reply, self.order.orders, self.order.stock,
                                      self.order.deadlines, self.counts, self.splits, self.order.journal))


def execute(binary, matrix, variant):
    """Run stock and checkout through the exact T11 batched native command path."""
    states = [Points(lots) for lots, _ in matrix]
    for index in range(max(len(trace) for _, trace in matrix)):
        active = [(state, trace[index]) for state, (_, trace) in zip(states, matrix, strict=True) if index < len(trace)]
        expiry, replies = [], {}
        for state, (tick, key, _) in active:
            if variant == "skip_on_retry" and key in state.order.journal:
                expiry.append(())
                continue
            state.expire(tick)
            expiry.append(tuple(order for order, row in enumerate(state.order.orders, 1)
                                if row[0] == 1 and state.order.deadlines[order - 1] <= tick))
        for offset in range(max(map(len, expiry))):
            due = [(state, tick, orders[offset]) for (state, (tick, _, _)), orders in zip(active, expiry, strict=True)
                   if offset < len(orders)]
            released = TIMED["apply_native"](binary, [(state.order, TIMED["cancel"](order)) for state, _, order in due])
            assert released == [(4, 0)] * len(due)
            for state, tick, order in due:
                updated = list(state.order.orders)
                updated[order - 1] = (4, *updated[order - 1][1:])
                state.order.orders = tuple(updated)
                state.release(order, tick, False, variant)
        staged = []
        for i, (state, (tick, key, request)) in enumerate(active):
            if request is None:
                replies[i] = None
            elif key in state.order.journal:
                original, saved = state.order.journal[key]
                replies[i] = saved if original == request else (8, 0)
            else:
                staged.append((i, state, tick, key, request, state.order.stock, state.order.orders))
        decisions = TIMED["apply_native"](binary, [(state.order, request[:5]) for _, state, _, _, request, _, _ in staged])
        for (i, state, tick, key, request, stock, orders), reply in zip(staged, decisions, strict=True):
            _, order, _, _, _, points = request
            if reply[0] == 1:
                if sum(row[0] for row in state.counts.values()) < points:
                    state.order.stock, state.order.orders = stock, orders
                    reply = INSUFFICIENT
                else:
                    state.reserve(order, points)
                    state.order.deadlines[order - 1] = tick + 5
            elif reply[0] in (4, 5):
                state.release(order, tick, reply[0] == 5, variant)
            state.order.journal[key] = (request, reply)
            replies[i] = reply
        for i, ((state, (tick, _, _)), expired) in enumerate(zip(active, expiry, strict=True)):
            state.observe(tick, expired, replies[i], variant)
    return [state.observations for state in states]


def audit(matrix, actual, expected):
    """Check the full trace for every request and preserve the earliest visible counterexample."""
    differences = Counter()
    first = None
    for (lots, trace), observations, goal in zip(matrix, actual, expected, strict=True):
        for index, (seen, target) in enumerate(zip(observations, goal, strict=True), 1):
            altered = [name for name in target if seen[name] != target[name]]
            if altered:
                differences.update(["observations", *altered])
                if first is None:
                    first = {"lots": lots, "prefix": trace[:index], "expected": target, "observed": seen}
    raw = ("\n".join(json.dumps(row, sort_keys=True, separators=(",", ":")) for row in actual) + "\n").encode()
    return raw, {"mismatches": differences, "first": first, "sha256": digest(raw)}


def main():
    """Build the exact package dependencies and repeat all finite histories at O0 and O3."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    matrix = tasks()
    expected = [oracle(*case) for case in matrix]
    rustc = os.environ.get("RUSTC", "rustc")
    results, streams = {}, {}
    with TemporaryDirectory(prefix="llmlang-t19-") as folder:
        work = Path(folder)
        try:
            with STOCK["server"](args.server, work / "catalog") as client:
                authored = STOCK["author"](client, "reference", False)
                stock = client.call("commit_workspace", STOCK["scope"](authored))
                _, provider = PRICE["provider"](client, "base")
                consumer = PRICE["consumer"](client, "checkout", "1", provider)
                PRICE["check_call"](PRICE["observe"](client, consumer), consumer["identities"]["function"], provider)
                checkout = PRICE["commit"](client, consumer, "1")
                archive = json.loads(T11.with_name("evidence.json").read_bytes())
                assert archive["stock"] == authored["identities"] and archive["checkout"] == consumer["identities"]
                for optimize in (False, True):
                    binary = DOMAIN["build"](client, stock, checkout, optimize, work, rustc)
                    for variant in VARIANTS:
                        actual = execute(binary, matrix, variant)
                        raw, observed = audit(matrix, actual, expected)
                        assert bool(observed["mismatches"]) == (variant != "reference")
                        if optimize:
                            assert raw == streams[variant] and observed == results[variant]
                        else:
                            streams[variant], results[variant] = raw, observed
        finally:
            STOCK["shutdown_suite_daemons"]()
    if args.generated:
        args.generated.mkdir()
        inputs = (json.dumps(matrix, separators=(",", ":")) + "\n").encode()
        (args.generated / "inputs.json.gz").write_bytes(gzip.compress(inputs, mtime=0))
        for name, data in streams.items():
            (args.generated / f"{name}.jsonl.gz").write_bytes(gzip.compress(data, mtime=0))
    print(json.dumps({"server_revision": STOCK["PIN"], "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
                      "histories": len(matrix), "operations_per_variant_and_build": sum(len(trace) for _, trace in matrix),
                      "results": results, "examples": dict(zip(("cancel", "retry", "maximum"), expected[-3:], strict=True)),
                      "dependencies": {"stock": authored["identities"], "checkout": consumer["identities"], "pricing": provider},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), T11, T11.with_name("evidence.json"), TIMED["T08"],
                          ROOT / "agent-test-tasks/examples/T19-expiring-points.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
