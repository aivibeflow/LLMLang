"""Plot encoded address growth beside actual SQLite page growth."""

import argparse
from html import escape
import json
from pathlib import Path

LAYOUTS = ("whole", "by-kind", "by-record")
EDITS = ("recursive", "foreign", "proof")


def chart(receipt):
    """Compare actual file growth and new encoded bytes in KiB."""
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" width="820" height="357" viewBox="0 0 820 357">',
             '<title>Mixed archive storage growth after an edit</title>',
             '<desc>Paired horizontal bars compare new encoded addresses and SQLite file growth in KiB.</desc>',
             '<rect width="100%" height="100%" fill="white"/>',
             '<g font-family="sans-serif" fill="#1f292c" font-size="12">',
             '<text x="16" y="27" font-size="19">Mixed archive storage growth after an edit</text>',
             '<rect x="16" y="44" width="14" height="8" fill="#27647d"/><text x="37" y="52">New encoded addresses</text>',
             '<rect x="240" y="44" width="14" height="8" fill="#a44522"/><text x="261" y="52">SQLite file growth</text>']
    for i, layout in enumerate(LAYOUTS):
        left = 101 + i * 240
        right = left + 198
        lines.append(f'<text x="{(left+right)/2:g}" y="85" text-anchor="middle">{escape(layout)}</text>')
        for tick in (0, 350, 700):
            x = left + 198 * tick / 700
            lines.append(f'<path d="M{x:.2f},98V302" stroke="#dbe3e6"/>')
            lines.append(f'<text x="{x:.2f}" y="319" text-anchor="middle">{tick}</text>')
        for j, edit in enumerate(EDITS):
            row = receipt["layouts"][layout][edit]
            values = (row["logical_new_address_bytes"], row["after"]["file_bytes"] - row["before"]["file_bytes"])
            y = 119 + j * 65
            if i == 0:
                lines.append(f'<text x="16" y="{y+14}">{edit}</text>')
            for n, (value, fill) in enumerate(zip(values, ("#27647d", "#a44522"), strict=True)):
                width = (value / 1024) * 198 / 700
                lines.append(f'<rect x="{left}" y="{y+n*13}" width="{width:.2f}" height="10" fill="{fill}"/>')
    lines += ['<text x="437" y="344" text-anchor="middle">Additional storage (KiB)</text>', '</g>', '</svg>']
    return '\n'.join(lines) + '\n'


def main():
    """Regenerate the figure from the exact archive receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    print(chart(json.loads(args.evidence.read_bytes())), end="")


if __name__ == "__main__":
    main()
