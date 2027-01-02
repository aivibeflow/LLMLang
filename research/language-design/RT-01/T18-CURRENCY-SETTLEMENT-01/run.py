"""Compare exact currency settlement and frozen-rate refund replay on public fixtures."""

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
T17_RECEIPT = HERE.parent / "T17-DISCOUNT-ALLOCATION-01/evidence.json"
REFUND = runpy.run_path(str(T16_SOURCE))
PRICE, JOURNAL = REFUND["PRICE"], REFUND["JOURNAL"]
POLICIES = ("reference", "independent_line_rounding", "decimal_truncation")


def digest(data):
    """Identify exact source and ordered observation streams."""
    return sha256(data).hexdigest()


def oracle(lines, n, d):
    """Round the exact rational total to even and assign unpaid remainder units by priority."""
    ideals = tuple(Fraction(p * n, d) for p in lines)
    target = round(sum(ideals))
    kept = [int(x) for x in ideals]
    priority = sorted(range(len(lines)), key=lambda i: (kept[i] - ideals[i], i))
    for index in priority[:target - sum(kept)]:
        kept[index] += 1
    return target, *kept


def nearest_even(floor, remainder):
    """Generate the native comparison against half and exact quotient parity."""
    return (f"{floor} + (if 2 * {remainder} > denominator || (2 * {remainder} == denominator && "
            f"{floor} - 2 * ({floor} / 2) == 1) {{ 1 }} else {{ 0 }})")


def body(policy):
    """Author the fixed-position scalar projection and one range-preserving policy fault."""
    rate = "let numerator = n * 100 / d; let denominator = 100;" if policy == "decimal_truncation" else (
        "let numerator = n; let denominator = d;")
    ranking = " + ".join(f"(if {value} > remainder || ({value} == remainder && {index} < position) {{ 1 }} else {{ 0 }})"
                         for index, value in enumerate(("ra", "rb", "rc", "re"), 1))
    line_choice = nearest_even("floor", "remainder") if policy == "independent_line_rounding" else (
        "floor + (if rank < target - fa - fb - fc - fe { 1 } else { 0 })")
    return f"""{{
        {rate}
        let gross = numerator * (a + b + c + e);
        let total_floor = gross / denominator;
        let total_remainder = gross - denominator * total_floor;
        let target = {nearest_even("total_floor", "total_remainder")};
        if position == 0 {{ return target; }}
        let fa = numerator * a / denominator;
        let fb = numerator * b / denominator;
        let fc = numerator * c / denominator;
        let fe = numerator * e / denominator;
        let ra = numerator * a - denominator * fa;
        let rb = numerator * b - denominator * fb;
        let rc = numerator * c - denominator * fc;
        let re = numerator * e - denominator * fe;
        let floor = if position == 1 {{ fa }} else {{ if position == 2 {{ fb }} else {{ if position == 3 {{ fc }} else {{ fe }} }} }};
        let remainder = if position == 1 {{ ra }} else {{ if position == 2 {{ rb }} else {{ if position == 3 {{ rc }} else {{ re }} }} }};
        let rank = {ranking};
        {line_choice}
    }}"""


def author(client, policy):
    """Publish a bounded native conversion subject and retain its exact identities."""
    package = f"t18_{policy}"
    work = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
    signature = "(a: I64, b: I64, c: I64, e: I64, n: I64, d: I64, position: I64) -> I64"
    operations = PRICE["declaration"](package, "convert", signature, body(policy), "0 <= a <= 40000", ())
    operations[0]["rules"] = []
    staged = PRICE["change"](client, work, package, [PRICE["edition"]("1"), *operations])
    report = client.call("verify_workspace", PRICE["scope"](staged))["report"]["report"]
    assert report["status"] == "NO_OBLIGATIONS"
    return package, client.call("commit_workspace", PRICE["scope"](staged)), staged["identities"]


def extended_refund(client):
    """Ask the ordinary verifier to check the exact T16 body with widened target payment bounds."""
    package = "t18_target"
    work = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
    domain = REFUND["DOMAIN"].replace("40000", "40000000")
    staged = PRICE["change"](client, work, package, [PRICE["edition"]("1"), *PRICE["declaration"](
        package, "refund", REFUND["SIGNATURE"], REFUND["source"]("reference"), domain, REFUND["RULES"])])
    report = client.call("verify_workspace", PRICE["scope"](staged))["report"]["report"]
    assert report["status"] == "VERIFIED"
    published = client.call("commit_workspace", PRICE["scope"](staged))
    return package, published, {"identities": staged["identities"], "status": report["status"],
                                "boogie_source_sha256": report["boogie_source_sha256"], "checks": report["checks"]}


def native(client, package, published, optimize):
    """Load the hosted scalar conversion entry while preserving its native rounding."""
    built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": optimize})
    entry = getattr(ctypes.CDLL(built["artifact"]), f"llmlang_c_{package}_convert")
    entry.argtypes = (ctypes.c_int64,) * 7
    entry.restype = ctypes.c_int64
    return entry


def observe(entry, lines, n, d):
    """Observe the rounded order total and all original line values."""
    padded = lines + (0,) * (4 - len(lines))
    all_amounts = tuple(entry(*padded, n, d, position) for position in range(5))
    assert all_amounts[len(lines) + 1:] == padded[len(lines):]
    return all_amounts[:len(lines) + 1]


def grid():
    """Build an exact ordered input grid and selected public, equivalent-rate and range controls."""
    inputs = [(lines, n, d) for size in range(1, 5) for lines in product(range(4), repeat=size)
              for n, d in product(range(1, 9), repeat=2)]
    inputs.extend([((1, 1, 1), 1, 2), ((5,), 1, 2), ((1, 1, 1), 2, 4), ((5,), 2, 4),
                   ((1, 1, 1), 3, 2), ((40000,), 1000, 1), ((0, 20000, 10000, 10000), 1000, 1),
                   ((366, 367, 367), 999, 1000), ((366, 367, 367), 1000, 999)])
    return [(lines, n, d, oracle(lines, n, d)) for lines, n, d in dict.fromkeys(inputs)]


def matrix(entry, cases):
    """Compare native totals and lines and count exact half-neighbor and parity coverage."""
    counts = Counter()
    neighborhoods = Counter()
    witness = {}
    rows = []
    for lines, n, d, chosen in cases:
        actual = observe(entry, lines, n, d)
        quotient, remainder = divmod(sum(lines) * n, d)
        if 2 * remainder - d in (-2, 0, 2):
            neighborhoods[f"{2 * remainder - d}:{quotient % 2}"] += 1
        for label, differs in (("total", actual[0] != chosen[0]), ("lines", actual[1:] != chosen[1:]),
                               ("conservation", actual[0] != sum(actual[1:]))):
            if differs:
                counts[label] += 1
                witness.setdefault(label, {"lines": lines, "rate": (n, d), "expected": chosen, "observed": actual})
        rows.append(json.dumps((lines, n, d, actual), separators=(",", ":")))
    assert len(neighborhoods) == 6 and all(neighborhoods.values())
    data = ("\n".join(rows) + "\n").encode()
    return data, {"vectors": len(cases), "native_calls": 5 * len(cases), "sha256": digest(data),
                  "mismatches": counts, "first_by_kind": witness, "half_neighborhood_twice_num_by_parity": neighborhoods}


def frozen_rate(allocate, refund, fault="none"):
    """Keep the adapter out of retry identity and credit only frozen target payments."""
    session = JOURNAL["Session"]()
    observed = []
    source = (1, 1, 1)
    shipment = None
    counters = [0, 0, 0]
    snapshots = (
        (1, (18, 1, 0), ("X", 1, 2), ("Shipped", "X", 2), (0, 0, 0)),
        (1, (18, 1, 0), ("Y", 3, 2), ("Shipped", "X", 2), (0, 0, 0)),
        (2, (17, 1, 1), ("X", 2, 4), ("Refunded", "X", 1), (1, 0, 0)),
        (3, (17, 1, 2), ("Y", 3, 2), ("Refunded", "X", 1), (1, 1, 0)),
        (4, (17, 1, 3), ("Y", 3, 2), ("Refunded", "X", 0), (1, 1, 1)),
        (2, (17, 1, 1), ("Local", 1, 1), ("Refunded", "X", 1), (1, 1, 1)),
    )
    for step, (key, payload, (currency, n, d), expected, expected_state) in enumerate(snapshots, 1):
        reply, _ = session.prepare(key, payload, "reference")
        if reply is None:
            op, _, position = payload
            if op == 18:
                assert shipment is None
                target = observe(allocate, source, n, d)
                shipment = (currency, n, d, target)
                reply = ("Shipped", currency, target[0])
            else:
                actual_currency = currency if fault == "current_currency" else shipment[0]
                paid = observe(allocate, source, n, d)[position] if fault == "current_rate" else shipment[3][position]
                credit = refund(paid, 1, counters[position - 1], 0, 1)
                assert credit >= 0
                counters[position - 1] += 1
                reply = ("Refunded", actual_currency, credit)
            session.journal[key] = (payload, reply)
        assert shipment == ("X", 1, 2, (2, 1, 1, 0))
        observed.append({"step": step, "key": key, "payload": payload, "adapter": (currency, n, d),
                         "reply": reply, "counters": tuple(counters)})
        if reply != expected or tuple(counters) != expected_state:
            return {"first_divergence": step, "steps": observed}
    return {"first_divergence": None, "steps": observed}


def target_boundary(allocate, refund):
    """Check wider target refund arithmetic and reuse the exact T17 frozen source payments."""
    original = json.loads(T17_RECEIPT.read_bytes())["lines"][0]
    lines = tuple(original["paid"])
    assert lines == (366, 367, 367)
    equivalent = observe(allocate, lines, 1, 2)
    assert equivalent == observe(allocate, lines, 2, 4) == oracle(lines, 1, 2)
    maximum, = observe(allocate, (40000,), 1000, 1)[1:]
    first = refund(maximum, 20, 0, 0, 19)
    last = refund(maximum, 20, 19, first, 1)
    assert (first, last, first + last) == (38000000, 2000000, maximum)
    return {"prior_lines": lines, "equivalent_target": equivalent, "maximum_refunds": (first, last)}


def main():
    """Replay both optimization settings, exact finance controls and frozen-rate recovery."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    cases = grid()
    results, streams = {}, {}
    with TemporaryDirectory(prefix="llmlang-t18-") as folder:
        try:
            with PRICE["server"](args.server, Path(folder)) as client:
                target_package, target_pub, target_proof = extended_refund(client)
                for policy in POLICIES:
                    name, published, ids = author(client, policy)
                    first, second = (native(client, name, published, optimize) for optimize in (False, True))
                    encoded, observed = matrix(first, cases)
                    assert (encoded, observed) == matrix(second, cases)
                    assert bool(observed["mismatches"]) == (policy != "reference")
                    results[policy] = observed | {"identities": ids, "verification": "NO_OBLIGATIONS"}
                    streams[policy] = encoded
                    if policy == "reference":
                        old, new = (REFUND["native"](client, target_package, target_pub, level) for level in (False, True))
                        controls = {fault: frozen_rate(first, old, fault) for fault in ("none", "current_rate", "current_currency")}
                        assert controls == {fault: frozen_rate(second, new, fault) for fault in controls}
                        assert [row["first_divergence"] for row in controls.values()] == [None, 5, 4]
                        boundary = target_boundary(first, old)
                        assert boundary == target_boundary(second, new)
        finally:
            PRICE["shutdown_suite_daemons"]()
    if args.generated:
        args.generated.mkdir()
        for policy, data in streams.items():
            (args.generated / f"{policy}.jsonl.gz").write_bytes(gzip.compress(data, mtime=0))
    print(json.dumps({"server_revision": REFUND["PIN"], "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "verification": target_proof, "results": results,
                      "controls": controls, "boundary": boundary,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), T16_SOURCE, T17_RECEIPT, ROOT / "agent-test-tasks/examples/T18-currency-conversion.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
