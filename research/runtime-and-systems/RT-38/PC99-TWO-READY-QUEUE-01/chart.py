"""Draw the audited BootInfo descriptor counts as a portable SVG."""

import argparse
from html import escape
import json
from pathlib import Path

from audit import audit


def chart(summary):
    """Show the ordinary RAM and device portions of each measured BootInfo page."""
    rows = [("Original fastpath disabled", "fastpath-disabled"),
            ("Original upstream default", "upstream-default"),
            ("Capacity 128 (all 3 runs)", "capacity128-yield")]
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" width="690" height="218" viewBox="0 0 690 218"',
             ' role="img" aria-label="BootInfo descriptor counts by exact PC99 profile">',
             '<rect width="690" height="218" fill="white"/>',
             '<g fill="#172436" font-family="sans-serif" font-size="14">',
             '<text x="16" y="26" font-size="18">BootInfo descriptor counts in Bochs</text>',
             '<text x="16" y="196">Segment labels: device entries (gray), ordinary RAM entries (blue)</text>']
    for index, (label, name) in enumerate(rows):
        row = summary["bootinfo"][name]
        total, ram = row["descriptor_count"], row["ordinary_ram"]
        y = 55 + index * 40
        x = 234
        lines.append(f'<text x="16" y="{y + 16}">{escape(label)}</text>')
        for count, color in ((total - ram, "#55677b"), (ram, "#1c5f9e")):
            if count:
                lines.append(f'<rect x="{x}" y="{y}" width="{4 * count}" height="24" fill="{color}"/>')
                lines.append(f'<text x="{x + 8}" y="{y + 17}" fill="white">{count}</text>')
                x += 4 * count
        lines.append(f'<text x="{x + 8}" y="{y + 16}">{total}</text>')
    lines.extend(("</g>", "</svg>"))
    return "\n".join(lines) + "\n"


def main():
    """Generate the chart from the verified receipt without additional packages."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(chart(audit(json.loads(args.evidence.read_bytes()))))


if __name__ == "__main__":
    main()
