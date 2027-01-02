"""Plot cold phase and total elapsed ranges from the checked benchmark summary."""

import argparse
from html import escape
import json
from pathlib import Path


ROWS = (
    ("Generation", "cold", "obligation_generation"),
    ("Encoding", "cold", "encoding"),
    ("Solve and export", "cold", "solve_and_export"),
    ("Proof extraction", "cold", "proof_unwrap"),
    ("Certificate check", "cold", "certificate_check"),
    ("Exact lookup", "warm", "lookup"),
    ("Total, cold", "cold", "total"),
    ("Total, warm", "warm", "total"),
)


def graph(summary):
    width, height = 820, 425
    left, plot_width = 171, 605
    top, gap = 112, 36
    cases = list(summary["cases"].items())
    maxima = [data[mode][phase]["wall_ns"]["max"] for _, data in cases for _, mode, phase in ROWS]
    maximum_ms = 100 * ((max(maxima) + 100_000_000 - 1) // 100_000_000)

    def x(nanoseconds):
        return left + plot_width * nanoseconds / (maximum_ms * 1_000_000)

    svg = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" role="img" '
        'aria-labelledby="title desc">',
        '<title id="title">Elapsed time for exact scalar certificate phases</title>',
        '<desc id="desc">Medians and observed ranges for six executions of each mode and each point. '
        'The decision point uses squares and the identity point uses circles.</desc>',
        '<rect width="100%" height="100%" fill="white"/>',
        '<g font-family="sans-serif" fill="#17212b">',
        '<text x="20" y="31" font-size="22" font-weight="bold">Exact scalar certificate phases</text>',
        '<text x="20" y="55" font-size="14">Milliseconds · median and observed range · six samples per point and mode</text>',
    ]
    for tick in range(0, maximum_ms + 1, 100):
        xpos = x(tick * 1_000_000)
        svg.append(f'<line x1="{xpos:.1f}" x2="{xpos:.1f}" y1="93" y2="392" stroke="#d8dde3"/>')
        svg.append(f'<text x="{xpos:.1f}" y="412" text-anchor="middle" font-size="13">{tick}</text>')
    for index, (label, mode, phase) in enumerate(ROWS):
        ypos = top + index * gap
        svg.append(f'<text x="20" y="{ypos + 5}" font-size="14">{escape(label)}</text>')
        for ordinal, (case, data) in enumerate(cases):
            values = data[mode][phase]["wall_ns"]
            point_y = ypos + (-5 if ordinal == 0 else 6)
            low, middle, high = (x(values[key]) for key in ("min", "median", "max"))
            color = ("#0b5983", "#ad4b1a")[ordinal]
            svg.append(f'<line x1="{low:.1f}" x2="{high:.1f}" y1="{point_y}" y2="{point_y}" '
                       f'stroke="{color}" stroke-width="2"/>')
            if case == "decision_point":
                svg.append(f'<rect x="{middle - 3.5:.1f}" y="{point_y - 3.5}" width="7" height="7" fill="{color}"/>')
            else:
                svg.append(f'<circle cx="{middle:.1f}" cy="{point_y}" r="4" fill="{color}"/>')
    svg.extend((
        '<rect x="20" y="75" width="8" height="8" fill="#0b5983"/>',
        '<text x="35" y="83" font-size="13">Decision point</text>',
        '<circle cx="172" cy="79" r="4" fill="#ad4b1a"/>',
        '<text x="186" y="83" font-size="13">Identity point</text>',
        '</g></svg>',
    ))
    return "\n".join(svg) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("summary", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(graph(json.loads(args.summary.read_bytes())), encoding="utf-8")


if __name__ == "__main__":
    main()
