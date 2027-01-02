"""Draw the independently audited cursor controls in byte units."""

import argparse
import json
from pathlib import Path

from audit import audit


def chart(checked):
    """Compare both real cursor positions across the three implementations."""
    normal_a, mutant_a, b = (checked[key] for key in ("normal_a_cursor", "mutation_a_cursor", "normal_b_cursor"))
    rows = (("Positioned read and write", normal_a), ("Seek then read", mutant_a), ("Seek then write", mutant_a))
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" width="650" height="188" viewBox="0 0 650 188"',
             ' role="img" aria-label="Observed independent cursor positions across positional file operations">',
             '<rect width="650" height="188" fill="white"/>',
             '<g fill="#17263a" font-family="sans-serif" font-size="14">',
             '<text x="18" y="26" font-size="18">Observed cursors before the next sequential read</text>']
    for i, (name, a) in enumerate(rows):
        y = 53 + 34 * i
        lines.append(f'<text x="18" y="{y+5}">{name}</text>')
        lines.append(f'<path d="M257 {y}h336" stroke="#8997a8"/>')
        x_a, x_b = 257 + a * 56, 257 + b * 56
        lines.append(f'<circle cx="{x_a}" cy="{y}" r="6" fill="#285488"/>')
        lines.append(f'<rect x="{x_b-5}" y="{y-5}" width="10" height="10" fill="#51794d"/>')
    for value in range(7):
        x = 257 + value * 56
        lines.append(f'<text x="{x}" y="153">{value}</text>')
    lines.append('<text x="18" y="176">Byte offset: blue circle A, green square B.</text>')
    return "\n".join([*lines, "</g>", "</svg>", ""])


def main():
    """Generate the chart directly from an audited raw observation."""
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("raw", type=Path)
    p.add_argument("output", type=Path)
    args = p.parse_args()
    args.output.write_text(chart(audit(json.loads(args.raw.read_bytes()))))


if __name__ == "__main__":
    main()
