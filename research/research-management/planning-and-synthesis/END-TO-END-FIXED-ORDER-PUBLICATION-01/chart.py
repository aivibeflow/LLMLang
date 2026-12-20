"""Draw the observed paired wall-ratio spans from the independently checked receipt."""

import argparse
from html import escape
import json
import math
from pathlib import Path


ROUTES = {
    "C1": "C1 immutable", "C2": "C2 owner", "C3": "C3 one-delivery actor", "C4": "C4 handler",
}


def draw(data):
    """Show measured minima and maxima, with the paired median marked."""
    seeds = data["by_seed"]
    limits = [value for seed in seeds.values() for route in seed["paired_ratios"].values()
              for value in route["wall_ns"].values()]
    lower = min(-1, math.floor(math.log2(min(limits))))
    upper = max(1, math.ceil(math.log2(max(limits))))
    left, right = 250, 878

    def x(ratio):
        return left + (math.log2(ratio) - lower) * (right - left) / (upper - lower)

    svg = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 920 373" role="img" aria-labelledby="title desc">',
        '<title id="title">Wall-time ratios for the exact 48-case publication sweeps</title>',
        '<desc id="desc">Horizontal lines show the observed minimum to maximum. Dots show the median paired ratio to C2. The pale band marks ratios within a factor of 1.05 of C2. Values above one are slower.</desc>',
        '<rect width="920" height="373" fill="#fff"/>',
        '<g font-family="sans-serif" fill="#151515">',
        '<text x="24" y="26" font-size="17" font-weight="bold">Wall time per fixed-order publication sweep</text>',
        '<text x="24" y="47" font-size="13">Lines show ranges. Dots show medians of eight ratios paired with C2 in the same block.</text>',
        f'<rect x="{x(1/1.05):.2f}" y="57" width="{x(1.05) - x(1/1.05):.2f}" height="255" fill="#e6edf6"/>',
        f'<path d="M{x(1):.2f} 57v255" stroke="#667687" stroke-dasharray="4 4"/>',
    ]
    ticks = sorted({2 ** power for power in range(lower, upper + 1)}
                   | {1.5 * 2 ** power for power in range(lower, upper)})
    for value in ticks:
        pos = x(value)
        svg.extend((f'<path d="M{pos:.2f} 312v8" stroke="#151515"/>',
                    f'<text x="{pos:.2f}" y="338" font-size="12" text-anchor="middle">{value:.3g}</text>'))
    for index, (seed, result) in enumerate(sorted(seeds.items())):
        top = 73 + index * 124
        svg.append(f'<text x="24" y="{top}" font-size="13" font-weight="bold">Hash seed {escape(seed)}</text>')
        for offset, (route, name) in enumerate(ROUTES.items(), start=1):
            y = top + offset * 22
            row = result["paired_ratios"][route]["wall_ns"]
            begin, middle, end = (x(row[key]) for key in ("min", "median", "max"))
            svg.extend((f'<text x="36" y="{y+4}" font-size="12">{escape(name)}</text>',
                        f'<path d="M{begin:.2f} {y}H{end:.2f}" stroke="#315879" stroke-width="2"/>',
                        f'<circle cx="{middle:.2f}" cy="{y}" r="4" fill="#151515"/>'))
    svg.extend((f'<path d="M{left} 312H{right}" stroke="#151515"/>',
                '<text x="564" y="359" text-anchor="middle" font-size="13">Paired ratio to C2 on a logarithmic scale (above 1 is slower)</text>',
                '</g>', '</svg>'))
    return "\n".join(svg) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path)
    args = parser.parse_args()
    print(draw(json.loads(args.input.read_bytes())), end="")
