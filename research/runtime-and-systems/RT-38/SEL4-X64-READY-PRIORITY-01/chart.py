"""Plot disagreements on coherent and incoherent inputs from the exact replay."""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
rows = json.loads((HERE / "evidence.json").read_text())["levels"]["0"]["observations"]
labels = {"select_ready": "Candidate", "wrong_bank": "Wrong bank", "lowest_group": "Lowest group",
          "no_summary_guard": "No summary guard"}
parts = ['<svg xmlns="http://www.w3.org/2000/svg" width="700" height="340" viewBox="0 0 700 340" '
         'role="img" aria-labelledby="title desc">',
         '<title id="title">Disagreement with the independent ready-priority oracle</title>',
         '<desc id="desc">The candidate has no mismatches. Bank and group controls disagree on coherent '
         'views. The missing guard disagrees on every incoherent view.</desc>',
         '<rect width="700" height="340" fill="white"/>',
         '<g fill="#17262e" font-family="system-ui, sans-serif" font-size="14">',
         '<text x="19" y="30" font-size="18">Disagreements as a share of input class</text>',
         '<text x="175" y="57">0%</text><text x="305" y="57">50%</text><text x="438" y="57">100%</text>']
for index, (key, label) in enumerate(labels.items()):
    groups = rows[key]["groups"]
    coherent = [row for category, row in groups.items() if category != "incoherent_summary"]
    pairs = [(sum(group["differences"] for group in coherent), sum(group["cases"] for group in coherent)),
             (groups["incoherent_summary"]["differences"], groups["incoherent_summary"]["cases"])]
    y = 80 + index * 57
    parts.append(f'<text x="20" y="{y+18}">{label}</text>')
    for series, (diff, cases) in enumerate(pairs):
        top = y + 21 * series
        color = ("#337999", "#923d5c")[series]
        parts.append(f'<rect x="176" y="{top}" width="288" height="12" fill="#e7ebee"/>')
        parts.append(f'<rect x="176" y="{top}" width="{288*diff/cases:.3f}" height="12" fill="{color}"/>')
        group = ("coherent", "incoherent")[series]
        parts.append(f'<text x="479" y="{top+11}">{diff:,}/{cases:,} {group}</text>')
parts.append("</g></svg>")
(HERE / "disagreements.svg").write_text("\n".join(parts) + "\n")
