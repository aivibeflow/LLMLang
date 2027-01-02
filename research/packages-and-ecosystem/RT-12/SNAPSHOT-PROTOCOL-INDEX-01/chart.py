"""Plot all measured fixed-index protocol latency ranges on a common log axis."""

import argparse
from collections import defaultdict
from html import escape
import json
from math import floor, log10
from pathlib import Path
from statistics import median

PROTOCOLS = {"objects": ("#27647d", "Individual objects", "none"),
             "range": ("#a44522", "Coalesced ranges", "7 3"), "bulk": ("#4a7440", "Bulk bundle", "2 3")}
QUERIES = ("one", "quarter", "full")


def chart(receipt):
    """Make a standalone SVG from the raw nanosecond samples."""
    width, height = 860, 395
    top, bottom = 104, 313
    values = [row["wall_ns"] / 1e6 for cohort in receipt["cohorts"] for row in cohort["samples"]
              if row["index"] == "fixed"]
    lo, hi = floor(log10(min(values))), floor(log10(max(values))) + 1

    def y(value):
        return bottom - (log10(value) - lo) * (bottom - top) / (hi - lo)

    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}">',
           '<title>Snapshot delivery with a fixed-width cache index</title>',
           '<desc>Three panels show minimum, median and maximum loopback batch times by requested object count.</desc>',
           '<rect width="100%" height="100%" fill="white"/>',
           '<g font-family="sans-serif" fill="#1f292c" font-size="12">',
           '<text x="24" y="30" font-size="20">Verified snapshot delivery over loopback HTTP</text>',
           '<text x="24" y="53">Wall time in ms, logarithmic scale. Five trials per point.</text>']
    for idx, (color, label, dash) in enumerate(PROTOCOLS.values()):
        x = 24 + idx * 224
        out.append(f'<path d="M{x},76h20" stroke="{color}" stroke-width="2" stroke-dasharray="{dash}"/>')
        out.append(f'<text x="{x+26}" y="80">{escape(label)}</text>')
    for index, cohort in enumerate(receipt["cohorts"]):
        left = 72 + 260 * index
        right = left + 216
        out.append(f'<text x="{(left+right)/2:g}" y="98" text-anchor="middle">{cohort["objects"]} objects</text>')
        for power in range(lo, hi + 1):
            pos = y(10**power)
            out.append(f'<path d="M{left},{pos:.2f}H{right}" stroke="#dbe3e6"/>')
            if index == 0:
                out.append(f'<text x="{left-8}" y="{pos+4:.2f}" text-anchor="end">{10**power:g}</text>')
        samples = defaultdict(list)
        for row in cohort["samples"]:
            if row["index"] == "fixed":
                samples[row["workload"], row["protocol"]].append(row["wall_ns"] / 1e6)
        for i, protocol in enumerate(PROTOCOLS):
            color, _, dash = PROTOCOLS[protocol]
            points = []
            for j, query in enumerate(QUERIES):
                times = samples[query, protocol]
                x = left + 34 + 74 * j + 4 * (i - 1)
                mid, first, last = y(median(times)), y(min(times)), y(max(times))
                points.append(f'{x},{mid:.2f}')
                out.append(f'<path d="M{x},{first:.2f}V{last:.2f}" stroke="{color}"/>')
                out.append(f'<circle cx="{x}" cy="{mid:.2f}" r="3.5" fill="{color}"/>')
            out.append(f'<polyline points="{" ".join(points)}" fill="none" stroke="{color}" stroke-dasharray="{dash}"/>')
        for j, query in enumerate(QUERIES):
            x = left + 34 + 74 * j
            out.append(f'<text x="{x}" y="334" text-anchor="middle">{len(cohort["queries"][query])}</text>')
    out += ['<text x="444" y="365" text-anchor="middle">Requested objects in one verified batch</text>',
            '</g>', '</svg>']
    return '\n'.join(out) + '\n'


def main():
    """Read the archived timing run and reproduce its plot."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    args = parser.parse_args()
    print(chart(json.loads(args.receipt.read_bytes())), end="")


if __name__ == "__main__":
    main()
