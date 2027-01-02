"""Calibrate public T11 logical time, retry ordering and expiry events over native order commands."""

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
T08 = HERE.parent / "T08-ORDER-COMPOSITION-01/run.py"
DOMAIN = runpy.run_path(str(T08))
STOCK, PRICE = DOMAIN["STOCK"], DOMAIN["PRICE"]
TOTALS = (2, 0)
EMPTY = DOMAIN["EMPTY"]
VARIANTS = ("reference", "strict_expiry", "reverse_expiry", "skip_on_retry", "extend_on_retry")


def reserve(order, member=0):
    """Construct the public singleton reservation command without arrival time."""
    return 0, order, 1, 1, member


def cancel(order):
    """Construct the exact native lifecycle command used to release an expired order."""
    return 1, order, 0, 0, 0


def scenario_matrix():
    """Generate separate before, at and after deadline histories with equal-tick and horizon controls."""
    result = set()
    for start, order_pair, offset, action in product((0, 4, 995, 996, 1000), ((1, 2), (2, 1)),
                                                     (0, 1, 4, 5, 6), ("advance", "retry", "conflict", "ship")):
        tick = start + offset
        if tick > 1000:
            continue
        one, two = order_pair
        held = ((start, 1, reserve(one)), (start, 2, reserve(two)))
        option = {"advance": (tick, 0, None), "retry": (tick, 1, reserve(one)),
                  "conflict": (tick, 1, reserve(one, 1)), "ship": (tick, 3, (2, two, 0, 0, 0))}[action]
        tail = ((tick, 2, reserve(two)), (tick, 0, None), (tick, 1, reserve(one)))
        for length in range(4):
            result.add(held + (option,) + tail[:length])
        if tick < min(1000, start + 5):
            result.add(held + (option, (min(1000, start + 5), 0, None), (1000, 0, None)))
    return sorted(result, key=lambda trace: json.dumps(trace, separators=(",", ":")))


def snapshot(state, tick, events, reply):
    """Return the observations before the next event can mutate the session."""
    return {"tick": tick, "events": tuple(events), "reply": reply, "orders": state.orders, "stock": state.stock,
            "deadlines": tuple(state.deadlines), "journal": tuple((k, c, r) for k, (c, r) in sorted(state.journal.items()))}


@dataclass
class State:
    """Mutable experimental host state and its explicitly retained observations."""

    orders: tuple = (EMPTY, EMPTY)
    deadlines: list = field(default_factory=lambda: [None, None])
    stock: tuple = (2, 0, 0, 0, 0, 0)
    journal: dict = field(default_factory=dict)
    observations: list = field(default_factory=list)


def oracle(trace):
    """Specify logical expiry by set transition and derive stock independently from orders."""
    state = State()
    for tick, key, command in trace:
        events = tuple(index + 1 for index, record in enumerate(state.orders)
                       if record[0] == 1 and state.deadlines[index] <= tick)
        state.orders = tuple((4, *record[1:]) if index + 1 in events else record
                             for index, record in enumerate(state.orders))
        if command is None:
            reply = None
        elif key in state.journal:
            payload, original = state.journal[key]
            reply = original if command == payload else (8, 0)
        else:
            reply, state.orders = DOMAIN["step"](TOTALS, state.orders, command)
            if reply[0] == 1:
                state.deadlines[command[1] - 1] = tick + 5
            state.journal[key] = command, reply
        state.stock = DOMAIN["derive_stock"](TOTALS, state.orders)
        state.observations.append(snapshot(state, tick, events, reply))
    return state.observations


def apply_native(binary, work):
    """Batch ordinary reservation and release operations through the compiled native domain."""
    if not work:
        return []
    data = "\n".join(",".join(map(str, (*TOTALS, *state.stock, *state.orders[0], *state.orders[1], *command)))
                     for state, command in work) + "\n"
    run = subprocess.run([binary, "reference"], input=data, text=True, capture_output=True, check=True, timeout=55)
    assert not run.stderr
    replies = []
    for (state, _), line in zip(work, run.stdout.splitlines(), strict=True):
        reply, net, *material = map(int, line.split(","))
        assert len(material) == 16
        state.stock = tuple(material[:6])
        state.orders = tuple(material[6:11]), tuple(material[11:])
        replies.append((reply, net))
    return replies


def run_histories(binary, traces, variant):
    """Order timer releases before request handling and compare distinct negative controls."""
    states = [State() for _ in traces]
    for position in range(max(map(len, traces))):
        current = [(state, trace[position]) for state, trace in zip(states, traces, strict=True) if position < len(trace)]
        due = []
        for state, (tick, key, command) in current:
            if variant == "skip_on_retry" and key in state.journal:
                due.append([])
                continue
            limit = tick - int(variant == "strict_expiry")
            orders = [i + 1 for i, row in enumerate(state.orders) if row[0] == 1 and state.deadlines[i] <= limit]
            due.append(orders[::-1] if variant == "reverse_expiry" else orders)
        for expiry_index in range(max(map(len, due))):
            work = [(state, cancel(orders[expiry_index])) for (state, _), orders in zip(current, due, strict=True)
                    if expiry_index < len(orders)]
            replies = apply_native(binary, work)
            for (state, cmd), reply in zip(work, replies, strict=True):
                assert reply == (4, 0)
                rows = list(state.orders)
                index = cmd[1] - 1
                rows[index] = (4, *rows[index][1:])
                state.orders = tuple(rows)
        commands, indices, replies = [], [], {}
        for index, (state, (tick, key, command)) in enumerate(current):
            if command is None:
                replies[index] = None
            elif key in state.journal:
                payload, saved = state.journal[key]
                replies[index] = saved if command == payload else (8, 0)
                order_index = command[1] - 1
                if variant == "extend_on_retry" and payload == command and command[0] == 0 and state.orders[order_index][0] == 1:
                    state.deadlines[order_index] = tick + 5
            else:
                commands.append((state, command))
                indices.append(index)
        for index, reply in zip(indices, apply_native(binary, commands), strict=True):
            state, (tick, key, command) = current[index]
            if reply[0] == 1:
                state.deadlines[command[1] - 1] = tick + 5
            state.journal[key] = command, reply
            replies[index] = reply
        for index, (state, (tick, _, _)) in enumerate(current):
            state.observations.append(snapshot(state, tick, due[index], replies[index]))
    return [state.observations for state in states]


def compare(traces, actual, goals):
    """Compare the event order, replies, stock, terminal state, deadlines and journal at every operation."""
    differences, fields = 0, Counter()
    witness = None
    for trace, observed, expected in zip(traces, actual, goals, strict=True):
        for index, (got, wanted) in enumerate(zip(observed, expected, strict=True), 1):
            different = [key for key in wanted if got[key] != wanted[key]]
            if different:
                differences += 1
                fields.update(different)
                if witness is None:
                    witness = {"prefix": trace[:index], "expected": wanted, "observed": got}
    raw = ("\n".join(json.dumps(seen, sort_keys=True, separators=(",", ":")) for seen in actual) + "\n").encode()
    return {"mismatches": differences, "fields": fields, "first_mismatch": witness, "sha256": sha256(raw).hexdigest()}, raw


def main():
    """Run all logical histories against both native optimization routes and each fault."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    if args.generated:
        args.generated.mkdir()
    traces = scenario_matrix()
    expected = [oracle(trace) for trace in traces]
    required = ((4, 1, reserve(2)), (8, 0, None), (9, 1, reserve(2)), (9, 0, None))
    published = ((4, 1, reserve(2)), (4, 2, reserve(1)), (8, 0, None), (9, 3, (2, 2, 0, 0, 0)), (9, 1, reserve(2)))
    assert required not in traces and published not in traces
    traces.extend((required, published))
    one, two = oracle(required), oracle(published)
    expected.extend((one, two))
    assert one[2]["events"] == (2,) and one[2]["reply"] == (1, 606)
    assert one[2]["orders"][1][0] == 4 and one[3]["events"] == ()
    assert two[2]["stock"] == (0, 2, 0, 0, 0, 0) and two[3]["events"] == (1, 2) and two[3]["reply"] == (7, 0)
    assert two[4]["events"] == () and two[4]["reply"] == (1, 606)
    assert max(deadline for rows in expected for row in rows for deadline in row["deadlines"] if deadline is not None) == 1005
    rustc = os.environ.get("RUSTC", "rustc")
    outcomes, raw = {}, {}
    with TemporaryDirectory(prefix="llmlang-t11-") as directory:
        work = Path(directory)
        try:
            with STOCK["server"](args.server, work / "catalog") as client:
                authored = STOCK["author"](client, "reference", False)
                stock = client.call("commit_workspace", STOCK["scope"](authored))
                _, pricing_ids = PRICE["provider"](client, "base")
                checkout_edit = PRICE["consumer"](client, "checkout", "1", pricing_ids)
                PRICE["check_call"](PRICE["observe"](client, checkout_edit), checkout_edit["identities"]["function"], pricing_ids)
                checkout = PRICE["commit"](client, checkout_edit, "1")
                archive = json.loads((T08.parent / "evidence.json").read_bytes())
                assert authored["identities"] == archive["stock_ids"] and pricing_ids == archive["pricing_ids"]
                assert checkout_edit["identities"] == archive["checkout_ids"]
                for optimize in (False, True):
                    binary = DOMAIN["build"](client, stock, checkout, optimize, work, rustc)
                    for variant in VARIANTS:
                        result, raw_bytes = compare(traces, run_histories(binary, traces, variant), expected)
                        assert bool(result["mismatches"]) == (variant != "reference")
                        if not optimize:
                            outcomes[variant], raw[variant] = result, raw_bytes
                        else:
                            assert result == outcomes[variant] and raw_bytes == raw[variant]
        finally:
            STOCK["shutdown_suite_daemons"]()
    if args.generated:
        (args.generated / "traces.json.gz").write_bytes(gzip.compress((json.dumps(traces) + "\n").encode(), mtime=0))
        for variant, content in raw.items():
            (args.generated / f"{variant}.ndjson.gz").write_bytes(gzip.compress(content, mtime=0))
    print(json.dumps({"server_revision": STOCK["PIN"], "python": platform.python_version(),
                      "server_sha256": sha256(args.server.read_bytes()).hexdigest(),
                      "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
                      "traces": len(traces), "operations_per_variant_and_optimization": sum(map(len, traces)),
                      "maximum_deadline": 1005, "single_retry_example": one, "two_order_example": two, "outcomes": outcomes,
                      "stock": authored["identities"], "checkout": checkout_edit["identities"],
                      "sources_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest() for path in (
                          Path(__file__), T08, T08.parent / "evidence.json", ROOT / "agent-test-tasks/examples/T11-expiring-reservations.md")},
                     }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
