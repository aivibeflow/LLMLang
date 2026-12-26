"""Render the empirical CLI latency summary as an accessible single-panel SVG."""

import argparse
import json
from pathlib import Path
from statistics import median

ROUTES = ("boogie", "why3", "z3", "cvc5")
LABELS = {"boogie": "Boogie", "why3": "Why3", "z3": "Direct Z3", "cvc5": "Direct cvc5"}


def main():
    """Show minimum, median and maximum over six subjects and three repeats."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("timings", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    samples = json.loads(args.timings.read_text())["samples"]
    grouped = {route: [row["elapsed_ns"] / 1_000_000 for row in samples if row["route"] == route]
               for route in ROUTES}
    assert all(len(values) == 18 for values in grouped.values())
    axis_right = 650
    axis_left = 142
    limit = (int(max(map(max, grouped.values()))) // 100 + 1) * 100

    def x(value):
        """Place a measured duration on the shared linear millisecond scale."""
        return axis_left + value / limit * (axis_right - axis_left)

    svg = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 304" role="img" aria-labelledby="title desc">',
           '<title id="title">Elapsed command time for four scalar verification routes</title>',
           '<desc id="desc">Each route shows the median and minimum to maximum across 18 local CLI invocations.</desc>',
           '<rect width="800" height="304" fill="white"/>',
           '<g font-family="sans-serif" fill="#172133">',
           '<text x="26" y="34" font-size="20" font-weight="bold">Elapsed command time by route</text>',
           '<text x="26" y="58" font-size="13">6 subjects × 3 repeats per route. Dot shows median. Line shows range.</text>']
    step = max(100, (limit // 500) * 100)
    for tick in range(0, limit + 1, step):
        offset = x(tick)
        svg.extend([f'<path d="M{offset:.1f} 80v157" stroke="#d5dce7"/>',
                    f'<text x="{offset:.1f}" y="255" text-anchor="middle" font-size="12">{tick}</text>'])
    for row, (route, values) in enumerate(grouped.items()):
        y = 98 + row * 39
        low, mid, high = min(values), median(values), max(values)
        svg.extend([
            f'<text x="26" y="{y + 5}" font-size="15">{LABELS[route]}</text>',
            f'<path d="M{x(low):.1f} {y}H{x(high):.1f}" stroke="#245a88" stroke-width="3"/>',
            f'<circle cx="{x(mid):.1f}" cy="{y}" r="6" fill="#123858"/>',
            f'<text x="669" y="{y + 5}" font-size="14">{mid:.1f} ms</text>',
        ])
    svg.extend(['<text x="396" y="283" text-anchor="middle" font-size="13">Elapsed milliseconds</text>', '</g>', '</svg>'])
    args.output.write_text("\n".join(svg) + "\n")


if __name__ == "__main__":
    main()
