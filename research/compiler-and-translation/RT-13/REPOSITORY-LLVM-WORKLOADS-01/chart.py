"""Render archived timing spreads as a standalone SVG with no dependencies."""

from collections import defaultdict
from html import escape
import json
from math import ceil, log10
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent


def chart(data):
    """Draw each cohort and phase on its own labeled linear time scale."""
    panels = (
        ("Toolchain", "build_ns", "MCP build request"),
        ("Toolchain", "process_ns", "All shipped process cases"),
        ("Direct LLVM AOT", "build_ns", "opt + llc + native link"),
        ("Direct LLVM AOT", "process_ns", "C-driver process"),
    )
    cohorts = {"Toolchain": data["toolchain_builds"], "Direct LLVM AOT": data["direct_aot_builds"]}
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" width="970" height="445" '
           'viewBox="0 0 970 445" role="img" aria-labelledby="title description">',
           '<title id="title">Repository process workloads and direct LLVM AOT boundaries</title>',
           '<desc id="description">Four panels compare minimum, median and maximum time from '
           'three observations per workload and optimization level. Each panel has a separate scale.</desc>',
           '<rect width="970" height="445" fill="#fff"/>',
           '<g font-family="sans-serif" fill="#162538">',
           '<text x="22" y="30" font-size="20" font-weight="bold">Repository examples and direct LLVM AOT</text>',
           '<text x="22" y="51" font-size="13">Three trials per row. Line = min–max. Dot = median. '
           'Panels use separate time scales.</text>']
    for index, (cohort, field, phase) in enumerate(panels):
        x, y = 20 + index % 2 * 477, 80 + index // 2 * 171
        groups = defaultdict(list)
        for row in cohorts[cohort]:
            groups[row["workload"], row["level"]].append(row[field] / 1_000_000)
        largest = max(max(values) for values in groups.values())
        unit = 10 ** (int(ceil(log10(largest))) - 1)
        upper = ceil(largest / unit) * unit
        svg += [f'<text x="{x}" y="{y}" font-size="14" font-weight="bold">'
                f'{cohort} · {phase}</text>',
                f'<line x1="{x + 172}" y1="{y + 123}" x2="{x + 456}" y2="{y + 123}" stroke="#abb7c3"/>']
        for tick in (0, upper / 2, upper):
            point = round(x + 172 + tick / upper * 284, 1)
            svg.append(f'<text x="{point}" y="{y + 140}" text-anchor="middle" font-size="11">{tick:g} ms</text>')
        for offset, ((name, level), values) in enumerate(sorted(groups.items())):
            low, mid, high = (round(x + 172 + point / upper * 284, 1)
                              for point in (min(values), median(values), max(values)))
            row_y = y + 25 + offset * 25
            color = "#286086" if level == 0 else "#a44913"
            svg += [f'<text x="{x}" y="{row_y+4}" font-size="12">{escape(name)} O{level}</text>',
                    f'<line x1="{low}" x2="{high}" y1="{row_y}" y2="{row_y}" '
                    f'stroke="{color}" stroke-width="3"/>',
                    f'<circle cx="{mid}" cy="{row_y}" r="4.5" fill="{color}"/>']
    return "\n".join(svg + ["</g></svg>"]) + "\n"


if __name__ == "__main__":
    evidence = Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "evidence.json"
    print(chart(json.loads(evidence.read_text())), end="")
