"""Draw the audited material origins for the five root image pages as SVG."""

import argparse
import json
from pathlib import Path

from audit import PAGE, audit, decode, project


def chart(record):
    """Project exact file-backed, BSS and gap ranges into one image-layout diagram."""
    audit(record)
    run = record["runs"]["fastpath-disabled"]
    start, end, (code, data), _ = project(decode(run["blobs"]["module"]))
    data_at = data[1] - start
    tail = data_at + data[4]
    spans = [(0, code[3], "#1b4c86"), (code[4], data_at, "#aabac8"),
             (data_at, data_at + data[3], "#1b4c86"), (data_at + data[3], tail, "#578b5b"),
             (tail, end - start, "#d7bf83")]
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" width="710" height="146" viewBox="0 0 710 146"',
             ' role="img" aria-label="Observed PC99 root task material origins and page boundaries">',
             '<rect width="710" height="146" fill="white"/>',
             '<g fill="#172436" font-family="sans-serif" font-size="14">',
             '<text x="20" y="25" font-size="18">PC99 root image material origins</text>']
    for low, high, color in spans:
        x = 20 + 120 * low / PAGE
        width = 120 * (high - low) / PAGE
        lines.append(f'<rect x="{x:.3f}" y="47" width="{width:.3f}" height="30" fill="{color}"/>')
    for i in range((end - start) // PAGE + 1):
        x = 20 + 120 * i
        lines.append(f'<path d="M{x} 44v37" stroke="#172436"/>')
        lines.append(f'<text x="{x}" y="103">{start + i * PAGE:#x}</text>')
    lines.append('<text x="20" y="133">Dark blue file bytes, gray gap, green BSS, tan page tail</text>')
    lines.extend(("</g>", "</svg>"))
    return "\n".join(lines) + "\n"


def main():
    """Generate a page and segment diagram directly from the verified archive."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(chart(json.loads(args.evidence.read_bytes())))


if __name__ == "__main__":
    main()
