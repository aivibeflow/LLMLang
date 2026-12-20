"""Plot the four raw CPU-bracket samples with own and delegated values kept distinct."""

from decimal import Decimal
import json
from pathlib import Path
import sys


def main(first, second, image):
    """Render observed CPU times only, using a shared axis across replay cases."""
    rows = [(seed, case) for seed, path in ((37, first), (91, second))
            for case in json.loads(Path(path).read_bytes())["observations"]]
    maximum = max(case["total_cpu_ns"] for _, case in rows)
    unit = 1000
    axis_limit = (maximum + unit - 1) // unit * unit
    while axis_limit % (4 * unit):
        axis_limit += unit
    x0, width = 150, 350
    svg = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 620 264" role="img" aria-labelledby="title">',
        '<title id="title">Own and delegated thread CPU time in the sampled program brackets</title>',
        '<rect width="620" height="264" fill="white"/>',
        '<g font-family="sans-serif" font-size="13" fill="#182c40">',
        '<text x="20" y="24" font-weight="bold">Sampled thread CPU time</text>',
        '<text x="20" y="44">Fixed-pair probe, two replay seeds. Workload timing is outside scope.</text>',
    ]
    for index, (seed, case) in enumerate(rows):
        y = 76 + 34 * index
        own, delegated = case["own_cpu_ns"], case["delegate_cpu_ns"]
        rendered_own = own * width / axis_limit
        rendered_delegate = delegated * width / axis_limit
        svg.extend([
            f'<text x="20" y="{y + 13}">Seed {seed}, {case["profile"]} bytes</text>',
            f'<rect x="{x0}" y="{y}" width="{rendered_own:.2f}" height="17" fill="#17537e"/>',
            f'<rect x="{x0 + rendered_own:.2f}" y="{y}" width="{rendered_delegate:.2f}" height="17" fill="#9d6225"/>',
        ])
    for i in range(5):
        tick = Decimal(i * axis_limit) / (4 * unit)
        x = x0 + width * i / 4
        svg.append(f'<text x="{x:.2f}" y="224" text-anchor="middle">{tick.normalize():f}</text>')
    svg.extend([
        '<text x="519" y="224">µs</text>',
        '<rect x="150" y="240" width="15" height="12" fill="#17537e"/><text x="171" y="251">Own brackets</text>',
        '<rect x="284" y="240" width="15" height="12" fill="#9d6225"/><text x="305" y="251">Delegated bracket</text>',
        '</g></svg>',
    ])
    Path(image).write_text("\n".join(svg) + "\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
