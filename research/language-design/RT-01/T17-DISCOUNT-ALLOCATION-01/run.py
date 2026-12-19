"""Compare exact native remainder allocation and line refunds with public independent oracles."""

import argparse
from collections import Counter
import ctypes
from fractions import Fraction
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T16_SOURCE = HERE.parent / "T16-PARTIAL-REFUND-01/run.py"
T16_RECEIPT = T16_SOURCE.with_name("evidence.json")
REFUND = runpy.run_path(str(T16_SOURCE))
PRICE, JOURNAL = REFUND["PRICE"], REFUND["JOURNAL"]
VARIANTS = ("reference", "reverse_ties", "misdirected_cent")


def digest(data):
    """Identify exact artifact and source bytes."""
    return sha256(data).hexdigest()


def allocations(gross, discount):
    """Select a sum-preserving floor-or-ceiling vector by exact rounding error."""
    total = sum(gross)
    if total == 0:
        return (0,) * len(gross)
    targets = tuple(Fraction(discount * line, total) for line in gross)
    options = [(int(value),) if value.denominator == 1 else (int(value), int(value) + 1) for value in targets]
    best = min((row for row in product(*options) if sum(row) == discount),
               key=lambda row: (sum(abs(assigned - target) for assigned, target in zip(row, targets, strict=True)),
                                tuple(-assigned for assigned in row)))
    assert all(0 <= amount <= line for amount, line in zip(best, gross, strict=True))
    return best


def body(variant):
    """Author fixed-arity integer quotient and rank-based remainder allocation."""
    order = ">" if variant == "reverse_ties" else "<"
    rank = " + ".join(f"(if {value} > remainder || ({value} == remainder && {index} {order} position) {{ 1 }} else {{ 0 }})"
                      for index, value in enumerate(("ra", "rb", "rc", "re"), 1))
    positive = " + ".join(f"(if {value} > 0 {{ 1 }} else {{ 0 }})" for value in ("ra", "rb", "rc", "re"))
    choose = """if left > 0 && left < eligible {
        if rank == left - 1 { return floor; }
        if rank == left { return floor + 1; }
    }""" if variant == "misdirected_cent" else ""
    return f"""{{
    let total = a + b + c + e;
    if total == 0 {{ return 0; }}
    let fa = discount * a / total;
    let fb = discount * b / total;
    let fc = discount * c / total;
    let fe = discount * e / total;
    let ra = discount * a - total * fa;
    let rb = discount * b - total * fb;
    let rc = discount * c - total * fc;
    let re = discount * e - total * fe;
    let floor = if position == 1 {{ fa }} else {{ if position == 2 {{ fb }} else {{ if position == 3 {{ fc }} else {{ fe }} }} }};
    let remainder = if position == 1 {{ ra }} else {{ if position == 2 {{ rb }} else {{ if position == 3 {{ rc }} else {{ re }} }} }};
    let rank = {rank};
    let eligible = {positive};
    let left = discount - fa - fb - fc - fe;
    {choose}
    if rank < left {{ return floor + 1; }}
    floor
}}"""


def author(client, variant):
    """Publish one native allocation fixture with exact stable implementation identity."""
    package = f"t17_{variant}"
    signature = "(a: I64, b: I64, c: I64, e: I64, discount: I64, position: I64) -> I64"
    work = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
    declarations = PRICE["declaration"](package, "allocate", signature, body(variant), "0 <= discount <= 40000", ())
    declarations[0]["rules"] = []
    edit = PRICE["change"](client, work, package, [PRICE["edition"]("1"), *declarations])
    status = client.call("verify_workspace", PRICE["scope"](edit))["report"]["report"]["status"]
    assert status == "NO_OBLIGATIONS"
    return package, client.call("commit_workspace", PRICE["scope"](edit)), edit["identities"]


def native(client, package, publication, optimize):
    """Load the exact hosted scalar ABI for the native position projection."""
    built = client.call("build_package", {"snapshot_id": publication["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": optimize})
    entry = getattr(ctypes.CDLL(built["artifact"]), f"llmlang_c_{package}_allocate")
    entry.argtypes = (ctypes.c_int64,) * 6
    entry.restype = ctypes.c_int64
    return entry


def vector(entry, gross, discount):
    """Observe every real position and check trailing padding earns no credit."""
    padded = gross + (0,) * (4 - len(gross))
    raw = tuple(entry(*padded, discount, index) for index in range(1, 5))
    assert raw[len(gross):] == padded[len(gross):]
    return raw[:len(gross)]


def cases():
    """Enumerate small baskets, followed by selected public and maximum-gross cases."""
    grid = [(gross, discount) for size in range(1, 5) for gross in product(range(8), repeat=size)
            for discount in range(sum(gross) + 1)]
    grid.extend([((400, 400, 400), 100), ((606, 500), 100), ((400, 400, 400), 1200),
                 ((20000, 0, 10000, 10000), 39999), ((40000,), 40000), ((10000,) * 4, 39999)])
    return [(gross, discount, allocations(gross, discount)) for gross, discount in grid]


def matrix(entry, grid):
    """Check both global conservation and exact per-position allocation."""
    data, faults = [], Counter()
    witness = None
    for gross, discount, expected in grid:
        actual = vector(entry, gross, discount)
        assert sum(actual) == discount and all(0 <= amount <= value for amount, value in zip(actual, gross, strict=True))
        if actual != expected:
            faults["vectors"] += 1
            faults["positions"] += sum(left != right for left, right in zip(actual, expected, strict=True))
            if witness is None:
                witness = {"gross": gross, "discount": discount, "expected": expected, "actual": actual}
        data.append(json.dumps((gross, discount, actual), separators=(",", ":")))
    stream = ("\n".join(data) + "\n").encode()
    return stream, {"vectors": len(grid), "positions": sum(len(gross) for gross, _, _ in grid),
                    "native_calls": 4 * len(grid), "faults": faults, "first": witness, "sha256": digest(stream)}


def line_refunds(allocate, refund):
    """Apply the verified refund primitive to the frozen paid amount at each original position."""
    baskets = [
        ((400, 400, 400), (1, 1, 1), 100),
        ((606, 500), (1, 2), 100),
        ((1200, 1200, 0), (3, 4, 2), 125),
        ((400, 400), (2, 2), 800),
    ]
    results = []
    for gross, quantities, discount in baskets:
        assigned = vector(allocate, gross, discount)
        paid = [value - share for value, share in zip(gross, assigned, strict=True)]
        observations = []
        for position, (payment, units) in enumerate(zip(paid, quantities, strict=True), 1):
            for partition in REFUND["partitions"](units):
                returned, credits = 0, 0
                outcomes = []
                for q in partition:
                    observed = refund(payment, units, returned, credits, q)
                    assert observed == REFUND["entitlement"](payment, returned + q, units) - credits
                    returned += q
                    credits += observed
                    outcomes.append(observed)
                assert (returned, credits) == (units, payment)
                observations.append((position, partition, outcomes))
        assert sum(paid) == sum(gross) - discount
        results.append({"gross": gross, "quantities": quantities, "discount": discount, "allocated": assigned,
                        "paid": paid, "refund_prefixes": observations})
    return results


def identity_controls(allocate, refund):
    """Check original positions, shared single-line counters and first-request equality."""
    correct = vector(allocate, (400, 400, 400), 101)
    merged = vector(allocate, (800, 400), 101)
    expanded = (*vector(allocate, (400, 400), merged[0]), merged[1])
    assert correct == (34, 34, 33) and expanded == (34, 33, 34)
    payments = {1: (366, 367, 367), 2: (1100,), 3: (100,)}
    units = {1: (1, 1, 1), 2: (3,), 3: (1,)}
    session = JOURNAL["Session"]()
    counters = {order: [(0, 0)] * len(values) for order, values in payments.items()}
    operations = (
        (1, (17, 1, 2, 1), (1, 367)),
        (1, (17, 1, 1, 1), (8, 0)),
        (1, (17, 1, 2, 1), (1, 367)),
        (2, (17, 1, 4, 20), (9, 0)),
        (3, (16, 1, 0, 20), (7, 0)),
        (4, (17, 1, 2, 1), (4, 0)),
        (5, (16, 2, 0, 1), (1, 366)),
        (5, (17, 2, 1, 1), (8, 0)),
        (6, (17, 2, 1, 1), (1, 367)),
        (7, (17, 3, 4, 20), (6, 0)),
        (8, (17, 4, 4, 20), (5, 0)),
        (9, (16, 2, 0, 1), (1, 367)),
        (5, (16, 2, 0, 1), (1, 366)),
    )
    traces = []
    for key, payload, expected in operations:
        op, order, position, q = payload
        before = {key: values.copy() for key, values in counters.items()}
        reply, _ = session.prepare(key, payload, "reference")
        reused = reply is not None
        if not reused:
            if order not in counters:
                reply = (5, 0)
            elif order == 3:
                reply = (6, 0)
            elif op == 16 and len(counters[order]) != 1:
                reply = (7, 0)
            elif op == 17 and position > len(counters[order]):
                reply = (9, 0)
            else:
                index = position - 1 if op == 17 else 0
                returned, credits = counters[order][index]
                delta = refund(payments[order][index], units[order][index], returned, credits, q)
                reply = (4, 0) if delta == -1 else (1, delta)
                if delta >= 0:
                    before[order][index] = (returned + q, credits + delta)
                    counters[order][index] = before[order][index]
            session.journal[key] = (payload, reply)
        assert reply == expected and counters == before
        traces.append({"key": key, "payload": payload, "reply": reply, "counters": {k: v.copy() for k, v in counters.items()}})
    assert counters == {1: [(0, 0), (1, 367), (0, 0)], 2: [(3, 1100)], 3: [(0, 0)]}
    return {"product_grouping": {"positional": correct, "merged_then_redistributed": expanded}, "journal": traces}


def main():
    """Retain exhaustive small-basket observations with original per-line refund prefixes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    grid = cases()
    streams, results = {}, {}
    with TemporaryDirectory(prefix="llmlang-t17-") as folder:
        try:
            with PRICE["server"](args.server, Path(folder)) as client:
                refund_package, refund_publication, proved = REFUND["author"](client, "reference", True)
                archived = json.loads(T16_RECEIPT.read_bytes())["outcomes"]["reference"]["proof"]
                assert proved["ids"] == archived["ids"] and proved["verification"] == "VERIFIED"
                for variant in VARIANTS:
                    package, publication, identities = author(client, variant)
                    debug, optimized = (native(client, package, publication, level) for level in (False, True))
                    raw, observations = matrix(debug, grid)
                    assert (raw, observations) == matrix(optimized, grid)
                    assert bool(observations["faults"]) == (variant != "reference")
                    streams[variant] = raw
                    results[variant] = observations | {"identities": identities, "verification": "NO_OBLIGATIONS"}
                    if variant == "reference":
                        first, second = (REFUND["native"](client, refund_package, refund_publication, level) for level in (False, True))
                        lines = line_refunds(debug, first)
                        controls = identity_controls(debug, first)
                        assert lines == line_refunds(optimized, second) and controls == identity_controls(optimized, second)
        finally:
            PRICE["shutdown_suite_daemons"]()
    if args.generated:
        args.generated.mkdir()
        for name, stream in streams.items():
            (args.generated / f"{name}.jsonl.gz").write_bytes(gzip.compress(stream, mtime=0))
    print(json.dumps({"server_revision": REFUND["PIN"], "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "refund_ids": proved["ids"], "allocation": results, "lines": lines,
                      "identity_controls": controls,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), T16_SOURCE, T16_RECEIPT, ROOT / "agent-test-tasks/examples/T17-discount-allocation.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
