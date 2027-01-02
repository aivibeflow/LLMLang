"""Recompute the report's domain and discrepancy counts from interval cardinalities."""

import argparse
import json
from pathlib import Path


def quotes_between(lower, upper, quantities=range(1, 21)):
    """Count unit prices whose gross is in one inclusive interval for each quantity."""
    return sum(max(0, min(2000, upper // q) - max(0, -(-lower // q)) + 1)
               for q in quantities)


def main():
    """Verify recorded denominators and selected differences without running the fixture."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path, nargs="?", default=Path(__file__).with_name("evidence.json"))
    receipt = json.loads(parser.parse_args().receipt.read_text())
    axes = {
        1: (45001, 5000, 0),
        2: (40001, 37800, quotes_between(2201, 40000)),
        3: (40001, 39001, quotes_between(1000, 40000)),
        4: (40001, 37501, quotes_between(2500, 40000)),
        5: (800020, 16 * 39001, quotes_between(1000, 40000, range(5, 21))),
    }
    assert len(receipt["cells"]) == 10
    for axis, (direct, direct_delta, quote_delta) in axes.items():
        cells = [value for label, value in receipt["cells"].items() if int(label.split(":")[0]) == axis]
        assert len(cells) == 2 and cells[0] == cells[1]
        cell = cells[0]
        assert cell["reference_direct_inputs"] == direct
        assert cell["direct_nominal_differences"]["count"] == direct_delta
        assert cell["quote_rows_per_arm"] == quotes_between(0, 40000)
        assert cell["value_differences"]["missing_change"]["count"] == quote_delta
        assert cell["structure_differences"]["unit_operand"]["count"] == 2000 * 19
        for control in ("inline", "stale_required"):
            assert cell["value_differences"][control]["count"] == 0
            assert cell["structure_differences"][control]["count"] == 40020
    print("Verified ten cells and independent interval report counts.")


if __name__ == "__main__":
    main()
