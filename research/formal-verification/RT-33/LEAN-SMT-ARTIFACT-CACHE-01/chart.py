"""Draw the minimum and maximum of both reported exact replay stage samples."""

import argparse
from html import escape
import json
from math import log10
from pathlib import Path

STAGES = {
    "smt/cold_generated/rpc": "SMT cold generation and checking RPC",
    "smt/warm_local_receipt/rpc": "SMT local-history recheck RPC",
    "smt/imported_over_bad_local_file/rpc": "SMT imported-history recheck RPC",
    "lean_build": "Lean cold module build",
    "lean/unsigned/export_ns": "Lean unsigned proof export",
    "lean/unsigned/check_ns": "Lean cold Nanoda check",
    "lean/warm_exact/lookup_ns": "Lean reopened SQLite lookup and decode",
    "lean/warm_exact/check_elapsed_ns": "Lean warm Nanoda recheck",
}


def chart(ranges):
    """Render timings on one logarithmic axis with distinct stage labels."""
    axis_left, axis_width = 300, 440

    def x(milliseconds):
        return axis_left + axis_width * log10(milliseconds) / 4

    lines = ['<svg xmlns="http://www.w3.org/2000/svg" width="780" height="350" viewBox="0 0 780 350">',
             '<title>Scoped Lean and SMT replay stages</title>',
             '<desc>Minimum and maximum observed elapsed milliseconds from two samples per stage.</desc>',
             '<rect width="100%" height="100%" fill="white"/>',
             '<g font-family="sans-serif" font-size="12" fill="#1f292c">',
             '<text x="18" y="28" font-size="19">Elapsed verification and artifact replay stages</text>',
             '<text x="18" y="50">Minimum and maximum of two trials, ms (log scale)</text>']
    for tick in (1, 10, 100, 1000, 10000):
        position = x(tick)
        lines.append(f'<path d="M{position:.2f},66V320" stroke="#dbe3e6"/>')
        lines.append(f'<text x="{position:.2f}" y="337" text-anchor="middle">{tick}</text>')
    for index, (key, label) in enumerate(STAGES.items()):
        y = 81 + 30 * index
        low, high = (bounded / 1e6 for bounded in ranges[key])
        start, end = x(low), x(high)
        color = "#27647d" if key.startswith("smt/") else "#a44522"
        lines.append(f'<text x="18" y="{y + 4}">{escape(label)}</text>')
        lines.append(f'<path d="M{start:.2f},{y:.2f}H{end:.2f}" stroke="{color}" stroke-width="3"/>')
        for endpoint in (start, end):
            lines.append(f'<circle cx="{endpoint:.2f}" cy="{y:.2f}" r="3" fill="{color}"/>')
    return "\n".join([*lines, '</g>', '</svg>']) + "\n"


def main():
    """Reproduce the figure from the normalized timing ranges."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    args = parser.parse_args()
    print(chart(json.loads(args.receipt.read_bytes())["observed_range_ns"]), end="")


if __name__ == "__main__":
    main()
