"""Render the measured two-bit arithmetic carrier and its admission boundary."""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
rows = json.loads((HERE / "evidence.json").read_text())["native"]["traces"]["reference"]
parts = ['<svg xmlns="http://www.w3.org/2000/svg" width="470" height="330" viewBox="0 0 470 330" '
         'role="img" aria-labelledby="title desc">',
         '<title id="title">Conditional two-bit addition results</title>',
         '<desc id="desc">Rows are a and columns are b. Ten exact results labeled A have sums at most '
         'three. Six remaining cells are labeled O and show the observed modulo result outside admission.</desc>',
         '<rect width="470" height="330" fill="white"/>',
         '<g fill="#1b2c37" font-family="system-ui, sans-serif" font-size="14">',
         '<text x="18" y="25" font-size="18">Observed result by operand pair</text>',
         '<text x="34" y="71">a</text><text x="280" y="51">b</text>']
for i in range(4):
    parts.append(f'<text x="52" y="{102 + 50 * i}">{i}</text>')
    parts.append(f'<text x="{105 + 50 * i}" y="61">{i}</text>')
for cell in rows:
    x, y = 82 + 50 * cell["b"], 74 + 50 * cell["a"]
    label, color = ("A", "#d9edf4") if cell["admitted"] else ("O", "#f4e5d6")
    parts.append(f'<rect x="{x}" y="{y}" width="47" height="47" rx="4" fill="{color}"/>')
    parts.append(f'<text x="{x+11}" y="{y+28}">{cell["observed"]} {label}</text>')
parts.extend(['<text x="302" y="102">A  admitted exact sum</text>',
              '<text x="302" y="126">O  outside assumption</text>',
              '<text x="302" y="147">     modulo observation</text>',
              '<text x="82" y="302">16 observations, each measured in one exact ELF</text>', "</g></svg>"])
(HERE / "domain.svg").write_text("\n".join(parts) + "\n")
