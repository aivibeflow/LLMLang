"""Render local inference time and its measured nested components."""
import json
from pathlib import Path
d=json.loads(Path(__file__).with_name('evaluation-summary.json').read_bytes())['routes']
max_ns=max(row['wall_ns'] for row in d.values())
scale=410/max_ns
lines=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 760 176" role="img" aria-labelledby="title desc">',
'<title id="title">Sum of local model inference over eight calls per arm</title>',
'<desc id="desc">The measured model forward and matcher intervals are contained in each whole route total.</desc>',
'<rect width="760" height="176" fill="white"/>',
'<g font-family="system-ui" font-size="15" fill="#172554">']
for i,(key,label) in enumerate([('unconstrained','Unmasked'),('xgrammar','XGrammar')]):
    r=d[key]
    y=35+47*i
    native=r['model_forward_ns']*scale
    matcher=r['matcher_ns']*scale
    full=r['wall_ns']*scale
    lines.extend([f'<text x="16" y="{y+16}">{label}</text>',
      f'<rect x="144" y="{y}" width="{full:.2f}" height="22" fill="#cbd5e1"/>',
      f'<rect x="144" y="{y}" width="{native:.2f}" height="22" fill="#1d4ed8"/>',
      f'<rect x="{144+native:.2f}" y="{y}" width="{matcher:.2f}" height="22" fill="#bf5800"/>',
      f'<text x="{153+full:.2f}" y="{y+16}">{r["wall_ns"]/1e9:.2f} s</text>'])
lines.extend(['<text x="16" y="155">Blue: native model forward. Orange: matcher. Gray: remaining inference work.</text>','</g>','</svg>'])
print('\n'.join(lines))
