"""Verify split warehouse fulfillment using labeled unit ownership and exact native stock."""

import argparse
from collections import Counter, deque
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
T07 = HERE.parent / "T07-STOCK-LEDGER-01/run.py"
STOCK = runpy.run_path(str(T07))
TEMPLATE = HERE / "drive.rs"
VARIANTS = ("reference", "borrow_other_order", "return_already_shipped")
ZERO = (0, 0, 0)


def digest(raw):
    """Identify exact source inputs and ordered observation streams."""
    return sha256(raw).hexdigest()


def seed(totals, slots):
    """Create individual available warehouse units and absent order identities."""
    return tuple((0,) * quantity for quantity in totals), (None,) * slots


def oracle(state, command):
    """Find owned and available unit locations before choosing a full reference transition."""
    warehouses, original = state
    action, order, warehouse, quantity = command
    positions = [[(wh, index) for index, owner in enumerate(values) if owner == order]
                 for wh, values in enumerate(warehouses)]
    existing = original[order - 1]
    held = tuple(map(len, positions))
    if action == 0:
        if existing is not None:
            return (2, *ZERO), state
        available = [(wh, i) for wh, values in enumerate(warehouses) for i, owner in enumerate(values) if owner == 0]
        if len(available) < quantity:
            return (3, *ZERO), state
        moves = available[:quantity]
        first = Counter(wh for wh, _ in moves)
        allocations = tuple(first[wh] for wh in range(3))
        inserted = list(original)
        inserted[order - 1] = allocations
        original = tuple(inserted)
        reply, target = (1, *allocations), order
    elif existing is None:
        return (4, *ZERO), state
    elif not sum(held):
        return (5, *ZERO), state
    elif action == 1:
        if held[warehouse - 1] < quantity:
            return (6, *ZERO), state
        moves = positions[warehouse - 1][:quantity]
        reply, target = (7, sum(held) - quantity, 0, 0), -order
    else:
        moves = [pair for group in positions for pair in group]
        reply, target = (8, *held), 0
    updated = [list(values) for values in warehouses]
    for wh, i in moves:
        updated[wh][i] = target
    # Permuting units within the same owner class does not affect any projected result.
    return reply, (tuple(tuple(sorted(values)) for values in updated), original)


def projection(state):
    """Derive warehouse counts and every order record from individual unit ownership."""
    warehouses, original = state
    stock = tuple(amount for values in warehouses for amount in (
        values.count(0), sum(v > 0 for v in values), sum(v < 0 for v in values)))
    orders = []
    for identifier, allocated in enumerate(original, 1):
        if allocated is None:
            orders.extend((0,) * 13)
            continue
        held = tuple(values.count(identifier) for values in warehouses)
        shipped = tuple(values.count(-identifier) for values in warehouses)
        released = tuple(a - h - s for a, h, s in zip(allocated, held, shipped, strict=True))
        assert min(released) >= 0
        orders.extend((1, *allocated, *held, *shipped, *released))
    return (*stock, *orders)


def commands():
    """Cover every small reachable change and representative larger quantities."""
    return tuple((action, order, warehouse, quantity) for order in (1, 2) for action, warehouses, quantities in (
        (0, (1,), (1, 2, 3, 4, 5, 6, 20)), (1, (1, 2, 3), (1, 2, 3, 20)), (2, (1,), (0,)))
                 for warehouse, quantity in product(warehouses, quantities))


def reachable(totals, domain):
    """Enumerate ownership states modulo permutations of identical warehouse units."""
    start = seed(totals, 2)
    queue = deque((start,))
    known = {start}
    while queue:
        state = queue.popleft()
        for command in domain:
            _, changed = oracle(state, command)
            if changed not in known:
                queue.append(changed)
                known.add(changed)
    return sorted(known, key=projection)


def vector(values):
    """Serialize an exact fixed-order row for the independent native driver."""
    return ",".join(map(str, values))


def matrix():
    """Retain every next transition in the two-order grid and prefix witnesses at the public bounds."""
    inputs, goals, contexts = [], [], []
    commands_ = commands()
    states = 0
    for totals in product(range(3), repeat=3):
        reached = reachable(totals, commands_)
        states += len(reached)
        for state in reached:
            for command in commands_:
                reply, changed = oracle(state, command)
                inputs.append(vector((*totals, *projection(state), *command)))
                goals.append((*reply, *projection(changed)))
                contexts.append((totals, command))
    examples = [
        ((2, 3, 1), ((0, 1, 1, 4), (1, 1, 2, 3), (1, 1, 2, 1), (2, 1, 1, 0))),
        ((1, 1, 1), ((0, 8, 1, 20), (0, 8, 1, 2), (0, 2, 1, 1), (1, 8, 3, 1), (2, 2, 1, 0))),
        ((10, 10, 10), ((0, 8, 1, 20), (0, 7, 1, 10), (1, 8, 1, 10), (1, 7, 3, 5), (2, 8, 1, 0), (2, 7, 1, 0))),
    ]
    snapshots = []
    for totals, trace in examples:
        state = seed(totals, 8)
        record = []
        for command in trace:
            inputs.append(vector((*totals, *projection(state), *command)))
            context = totals, command
            contexts.append(context)
            reply, state = oracle(state, command)
            after = projection(state)
            record.append({"command": command, "reply": reply, "stock": after[:9], "orders": after[9:]})
            goals.append((*reply, *after))
        snapshots.append(record)
    return ("\n".join(inputs) + "\n").encode(), goals, contexts, states, snapshots


def build(client, published, optimize, folder, rustc):
    """Link the fixture directly against the three native LLMLang stock operations."""
    artifact = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                              "optimize": optimize})
    code = TEMPLATE.read_text()
    for label in ("construct", *STOCK["OPERATIONS"]):
        code = code.replace(f"@{label}@", artifact["exports"][f"t07_reference.{label}"])
    source = folder / f"split-{optimize}.rs"
    native = source.with_suffix("")
    source.write_text(code)
    subprocess.run([rustc, "--edition=2021", source, "--extern", f"stock_native={artifact['artifact']}", "-o", native],
                   check=True, timeout=55)
    return native


def compare(raw, goals, inputs, contexts):
    """Compare ordered replies, warehouse and full order states, including conservation controls."""
    fields = Counter()
    first = None
    for line, wanted, context, incoming in zip(raw.splitlines(), goals, contexts, inputs, strict=True):
        values = tuple(map(int, line.split(b",")))
        assert len(values) == len(wanted)
        totals, _ = context
        for wh, initial in enumerate(totals):
            columns = values[4 + 3 * wh:7 + 3 * wh]
            assert min(columns) >= 0 and sum(columns) == initial
        for offset in range(13, len(values), 13):
            active, *record = values[offset:offset + 13]
            assert min(record) >= 0
            for wh in range(3):
                assert record[wh] == record[3 + wh] + record[6 + wh] + record[9 + wh]
            assert active or not any(record)
        if values != wanted:
            fields.update(["observations", *(field for field, got, target in (
                ("reply", values[:4], wanted[:4]), ("stock", values[4:13], wanted[4:13]),
                ("orders", values[13:], wanted[13:])) if got != target)])
            if first is None:
                first = {"inputs": incoming.decode(), "context": context, "expected": wanted, "actual": values}
    return {"sha256": digest(raw), "fields": fields, "first": first}


def main():
    """Build the exact native subject and audit both optimization settings and controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    data, goals, contexts, states, examples = matrix()
    encoded = data.splitlines()
    rustc = os.environ.get("RUSTC", "rustc")
    results, streams = {}, {}
    with TemporaryDirectory(prefix="llmlang-t20-") as folder:
        work = Path(folder)
        try:
            with STOCK["server"](args.server, work / "catalog") as client:
                edited = STOCK["author"](client, "reference", False)
                assert client.call("verify_workspace", STOCK["scope"](edited))["report"]["report"]["status"] == "NO_OBLIGATIONS"
                archived = json.loads(T07.with_name("evidence.json").read_bytes())
                assert edited["identities"] == archived["runs"]["reference"]["ids"]
                published = client.call("commit_workspace", STOCK["scope"](edited))
                for optimize in (False, True):
                    binary = build(client, published, optimize, work, rustc)
                    for variant in VARIANTS:
                        run = subprocess.run([binary, variant], input=data, capture_output=True, check=True, timeout=75)
                        assert not run.stderr
                        outcome = compare(run.stdout, goals, encoded, contexts)
                        assert bool(outcome["fields"]) == (variant != "reference")
                        if optimize:
                            assert outcome == results[variant] and run.stdout == streams[variant]
                        else:
                            results[variant], streams[variant] = outcome, run.stdout
        finally:
            STOCK["shutdown_suite_daemons"]()
    if args.generated:
        args.generated.mkdir()
        (args.generated / "input.csv.gz").write_bytes(gzip.compress(data, mtime=0))
        for variant, stream in streams.items():
            (args.generated / f"{variant}.csv.gz").write_bytes(gzip.compress(stream, mtime=0))
    print(json.dumps({"server_revision": STOCK["PIN"], "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
                      "stock_identifiers": edited["identities"], "states": states, "inputs_per_variant_and_build": len(goals),
                      "input_sha256": digest(data), "results": results, "examples": examples,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), TEMPLATE, T07, T07.with_name("evidence.json"),
                          ROOT / "agent-test-tasks/examples/T20-split-fulfillment.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
