"""Enumerate the two T04 function domains in Python, using two seeded defects."""
import argparse
import json
from itertools import product


# (unit price, quantity, member, expected net cents) for the six T04 examples.
EXAMPLES = (
    (999, 1, True, 916),
    (1000, 1, True, 900),
    (1200, 1, True, 1100),
    (1212, 1, True, 1111),
    (1506, 2, True, 2762),
    (1506, 2, False, 2912),
)


def expected_rebate(gross, member):
    """Decision intervals derived from the threshold, crossover and cap."""
    if not member:
        return 0 if gross < 1000 else 100
    if 1000 <= gross < 1212:
        return 100
    if gross >= 3000:
        return 250
    return gross // 12


def rebate(gross, member, variant):
    ordinary = 100 if gross >= 1000 else 0
    if not member:
        return ordinary
    if variant == "nearest_half_up":
        offer = (gross + 6) // 12
    elif variant == "early_cap" and gross >= 2999:
        offer = 250
    else:
        offer = gross // 12
    return max(ordinary, min(offer, 250))


def compare(cases):
    total = failures = 0
    first = None
    for inputs, expected, actual in cases:
        total += 1
        if expected != actual:
            failures += 1
            if first is None:
                first = dict(inputs=inputs, expected=expected, actual=actual)
    return dict(total=total, failures=failures, first_mismatch=first)


def measure(variant):
    def quote(u, q, member):
        gross = u * q
        return gross - rebate(gross, member, variant)

    public = compare(
        ([u, q, m], net, quote(u, q, m)) for u, q, m, net in EXAMPLES
    )
    quotes = compare(
        ([u, q, m], u * q - expected_rebate(u * q, m), quote(u, q, m))
        for u, q, m in product(range(2001), range(1, 21), (False, True))
    )
    helpers = compare(
        ([g, m], expected_rebate(g, m), rebate(g, m, variant))
        for g, m in product(range(40001), (False, True))
    )
    return dict(examples=public, quote=quotes, rebate=helpers)


def results():
    return {v: measure(v) for v in ("reference", "nearest_half_up", "early_cap")}


def table(rows):
    yield "| Python variant | Public examples | All quote inputs | All rebate inputs |"
    yield "|---|---:|---:|---:|"
    for name, row in rows.items():
        counts = [f"{c['failures']:,} / {c['total']:,}" for c in row.values()]
        yield f"| `{name}` | " + " | ".join(counts) + " |"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--table", action="store_true", help="print the Markdown comparison")
    if parser.parse_args().table:
        print("\n".join(table(results())))
    else:
        print(json.dumps(results(), indent=2))
