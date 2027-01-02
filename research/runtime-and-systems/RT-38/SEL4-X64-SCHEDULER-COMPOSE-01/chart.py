"""Render exact disagreement counts for the composition and its wiring control."""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
groups = json.loads((HERE / "evidence.json").read_text())["native"]["groups"]
classes = [
    ("Idle", (groups["idle"],)),
    ("Singleton, both slots", (groups["singleton"],)),
    ("Distinct priorities, both orders", (groups["pair"],)),
    ("Eligible phase combinations", (groups["eligible_phase_pair"],)),
    ("Outside admitted view", tuple(groups[key] for key in (
        "missing_highest", "duplicate_highest", "incoherent_summary", "ineligible_highest", "unrelated_rows"
    ))),
]
image = ['<svg xmlns="http://www.w3.org/2000/svg" width="700" height="255" viewBox="0 0 700 255" '
         'role="img" aria-labelledby="title desc">',
         '<title id="title">Queue payload crossing control by observation class</title>',
         '<desc id="desc">The normal caller has zero differences for all 65,806 inputs. Swapped payloads '
         'differ in all singleton, pair and phase cases, zero idle and one of five outside the admitted view.</desc>',
         '<rect width="700" height="255" fill="white"/>',
         '<g fill="#17262e" font-family="system-ui, sans-serif" font-size="14">',
         '<text x="18" y="24" font-size="17">Disagreements with independent list oracle</text>']
for index, (label, subset) in enumerate(classes):
    total = sum(group["cases"] for group in subset)
    differences = sum(group["control_differences"] for group in subset)
    top = 42 + index * 40
    image.append(f'<text x="18" y="{top + 12}">{label}</text>')
    image.append(f'<rect x="270" y="{top}" width="280" height="15" fill="#e5ebef"/>')
    image.append(f'<rect x="270" y="{top}" width="{280 * differences / total:.2f}" '
                 'height="15" fill="#346b85"/>')
    image.append(f'<text x="572" y="{top + 12}">{differences:,}/{total:,} swapped</text>')
    image.append(f'<text x="270" y="{top + 31}">0/{total:,} candidate</text>')
image.append("</g></svg>")
(HERE / "observations.svg").write_text("\n".join(image) + "\n")
