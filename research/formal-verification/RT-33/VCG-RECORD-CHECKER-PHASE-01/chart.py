"""Render observed min–median–max times without adding the phases."""

import json
from pathlib import Path
import sys

PANELS = (
    ("Whole verify RPC", 600, 100, ("Total", "outer_ns")),
    ("Observed internal boundaries", 150, 25, ("Workspace prepare", "generation_ns"),
     ("Z3 request/reply", "z3_rpc_ns"), ("cvc5 solve/export", "cvc5_export_ns"), ("Carcara check", "carcara_check_ns")),
)
TRACKS = (("positive", "cold", "#125073"), ("positive", "warm", "#1f795b"),
          ("negative", "cold", "#a05021"), ("negative", "warm", "#883476"))


def render(data):
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 840 665" role="img" aria-labelledby="t d">',
           '<title id="t">Stock construction verification by phase</title>',
           '<desc id="d">Observed minima, medians and maxima for six samples per arm and phase. '
           'Unmeasured entries are omitted. Panel scales differ.</desc>',
           '<rect width="100%" height="100%" fill="white"/>',
           '<g font-family="sans-serif" font-size="14" fill="#192a34">',
           '<text x="25" y="32" font-size="23" font-weight="bold">Stock construction verification</text>',
           '<text x="25" y="57">Elapsed time in milliseconds · six samples per measured phase</text>']
    y = 94
    for heading, base_limit, interval, *phases in PANELS:
        values = [data["arms"][arm][phase][key]["max"] for _, key in phases for arm, phase, _ in TRACKS
                  if data["arms"][arm][phase][key] is not None]
        maximum = max(base_limit, interval * ((int(max(values) / 1e6) + interval) // interval))
        left, width = 238, 550

        def px(ns):
            return left + ns / 1e6 / maximum * width

        svg.append(f'<text x="25" y="{y}" font-weight="bold">{heading}</text>')
        y += 25
        bottom = y + 84 * len(phases)
        for tick in range(0, maximum + 1, interval):
            x = px(tick * 1e6)
            svg.append(f'<line x1="{x:.1f}" y1="{y - 8}" x2="{x:.1f}" y2="{bottom}" stroke="#d8e2e6"/>')
            svg.append(f'<text x="{x:.1f}" y="{bottom + 20}" text-anchor="middle">{tick}</text>')
        for name, key in phases:
            svg.append(f'<text x="25" y="{y + 15}">{name}</text>')
            for index, (arm, phase, color) in enumerate(TRACKS):
                row = data["arms"][arm][phase][key]
                if row is None:
                    continue
                py = y + 12 + index * 16
                low, median, high = (px(row[key]) for key in ("min", "median", "max"))
                svg.append(f'<text x="220" y="{py + 4}" text-anchor="end" font-size="11">{arm} {phase}</text>')
                svg.append(f'<line x1="{low:.1f}" x2="{high:.1f}" y1="{py}" y2="{py}" stroke="{color}" stroke-width="3"/>')
                svg.append(f'<circle cx="{median:.1f}" cy="{py}" r="4" fill="{color}"/>')
            y += 84
        y = bottom + 53
    svg.append('</g></svg>')
    return "\n".join(svg) + "\n"


if __name__ == "__main__":
    source = json.loads(Path(sys.argv[1]).read_bytes())
    Path(sys.argv[2]).write_text(render(source))
