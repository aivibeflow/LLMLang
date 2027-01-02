"""Plot the archived paired native build request durations."""

import argparse
import json
from math import ceil
from pathlib import Path


def chart(samples):
    """Compare matched fresh and primed requests on a shared millisecond axis."""
    pairs = [[pair["samples"][role]["edited"]["elapsed_ns"] / 1_000_000 for role in ("fresh", "primed")]
             for pair in samples["pairs"]]
    assert len(pairs) == 3 and all(value > 0 for pair in pairs for value in pair)
    maximum = ceil(max(max(pair) for pair in pairs) / 100) * 100
    start, end = 131, 530
    top, bottom = 73, 207

    def x(value):
        """Map elapsed milliseconds to the fixed horizontal plotting area."""
        return start + (end - start) * value / maximum

    lines = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="612" height="274" viewBox="0 0 612 274" '
        'role="img" aria-labelledby="title desc">',
        '<title id="title">Edited consumer build request duration</title>',
        '<desc id="desc">Three matched pairs. Each line joins its fresh circle and baseline-primed square.</desc>',
        '<rect width="612" height="274" fill="#ffffff"/>',
        '<g font-family="sans-serif" fill="#223247">',
        '<text x="18" y="27" font-size="18" font-weight="bold">Edited consumer build duration</text>',
        '<text x="18" y="48" font-size="13">Three paired requests on one host</text>',
    ]
    for i in range(6):
        value = i * maximum / 5
        xx = x(value)
        lines.extend((f'<line x1="{xx:.2f}" x2="{xx:.2f}" y1="{top}" y2="{bottom}" stroke="#d6dce3"/>',
                      f'<text x="{xx:.2f}" y="224" text-anchor="middle" font-size="12">{value:.0f}</text>'))
    for i, (fresh, primed) in enumerate(pairs, start=1):
        y = 63 + 42 * i
        left, right = x(fresh), x(primed)
        lines.extend((
            f'<text x="18" y="{y + 4}" font-size="13">Pair {i}</text>',
            f'<line x1="{left:.2f}" x2="{right:.2f}" y1="{y}" y2="{y}" stroke="#66788e" stroke-width="2"/>',
            f'<circle cx="{left:.2f}" cy="{y}" r="5.5" fill="#155f9c"/>',
            f'<rect x="{right - 5:.2f}" y="{y - 5}" width="10" height="10" fill="#ce6d25"/>',
            f'<text x="542" y="{y + 4}" font-size="11">{fresh:.0f} / {primed:.0f}</text>',
        ))
    lines.extend((
        '<circle cx="23" cy="245" r="5.5" fill="#155f9c"/>',
        '<text x="34" y="249" font-size="12">Fresh</text>',
        '<rect x="107" y="240" width="10" height="10" fill="#ce6d25"/>',
        '<text x="124" y="249" font-size="12">Baseline-primed</text>',
        '<text x="360" y="249" font-size="12">Elapsed request (ms)</text>',
        '</g></svg>',
    ))
    return "\n".join(lines) + "\n"


def main():
    """Read the raw sample file and write an editable SVG rendering."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("samples", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(chart(json.loads(args.samples.read_text())))


if __name__ == "__main__":
    main()
