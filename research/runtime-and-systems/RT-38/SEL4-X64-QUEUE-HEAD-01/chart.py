"""Render measured response counts by class from the frozen hosted replay."""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
groups = json.loads((HERE / "evidence.json").read_text())["native"]["groups"]
lines = ['<svg xmlns="http://www.w3.org/2000/svg" width="690" height="160" viewBox="0 0 690 160" '
         'role="img" aria-labelledby="title desc">',
         '<title id="title">Hosted queue-head observations by input class</title>',
         '<desc id="desc">Boundary encodings returned 480 head identities, 288 idle tags and 3,552 '
         'refusals. All 1,024 priority and order cases returned head identities.</desc>',
         '<rect width="690" height="160" fill="white"/>',
         '<g fill="#17262e" font-family="system-ui, sans-serif" font-size="14">']
labels = {"boundaries": "Boundary encodings", "every_priority_order": "All priorities and both orders"}
palette = {"head": "#2d647e", "idle": "#8b566b", "refusal": "#415057"}
for row, (group, counts) in enumerate(groups.items()):
    top = 25 + row * 67
    label = labels[group]
    description = ", ".join(f"{count:,} {name}" for name, count in counts.items())
    lines.append(f'<text x="16" y="{top}">{label} ({sum(counts.values()):,} inputs)</text>')
    left = 16
    for name, count in counts.items():
        width = 650 * count / 4320
        lines.append(f'<rect x="{left:.2f}" y="{top+9}" width="{width:.2f}" height="13" fill="{palette[name]}"/>')
        left += width
    lines.append(f'<text x="16" y="{top+41}">{description}</text>')
lines.append("</g></svg>")
(HERE / "observations.svg").write_text("\n".join(lines) + "\n")
