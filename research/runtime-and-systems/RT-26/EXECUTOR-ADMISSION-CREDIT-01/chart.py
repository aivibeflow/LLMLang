"""Draw the verified provider credit checkpoints without additional packages."""

import argparse
from pathlib import Path

from audit import get, provider


def chart(source):
    """Render the independently audited reserve, acknowledgment and settlement states."""
    checkpoints = {row[0]: row for row in provider(get(source))["reference_rows"]}
    labels = (("reserve_a", "A starts with a reservation"),
              ("acknowledge_cancel", "Cancellation acknowledged"),
              ("settle_a", "Two-byte result settled"))
    colors = ("#285488", "#537e4b", "#8898a7")
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" width="710" height="205" viewBox="0 0 710 205"',
             ' role="img" aria-label="Five-byte research provider credit by checkpoint">',
             '<rect width="710" height="205" fill="white"/>',
             '<g fill="#13263b" font-family="sans-serif" font-size="14">',
             '<text x="18" y="24" font-size="18">Research-provider credit (bytes)</text>']
    for i, (event, label) in enumerate(labels):
        y, x = 45 + 43 * i, 250
        lines.append(f'<text x="18" y="{y + 19}">{label}</text>')
        for value, color in zip(checkpoints[event][1:4], colors, strict=True):
            if value:
                lines.append(f'<rect x="{x}" y="{y}" width="{76 * value}" height="27" fill="{color}"/>')
                lines.append(f'<text x="{x + 10}" y="{y + 19}" fill="white">{value}</text>')
                x += 76 * value
    lines.append('<text x="18" y="189">Blue reserved, green committed, gray available. Labels are bytes.</text>')
    return "\n".join([*lines, "</g>", "</svg>", ""])


def main():
    """Write the SVG representation of the audited provider replay."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("provider_replay", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(chart(args.provider_replay))


if __name__ == "__main__":
    main()
