"""Render the exact local-process timing comparison from summary.json."""
import json
from pathlib import Path
p=Path(__file__).resolve().parent
s=json.loads((p/'summary.json').read_text())['costs']
bars=[(label,s[key]['wall_ns']/1e9) for label,key in (
 ('Baseline: evaluation','baseline'),('Selected: evaluation','selected_evaluation_only'),
 ('Selected: development + evaluation','selected_full_workflow'))]
lines=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 780 185" role="img" aria-labelledby="title desc">',
'<title id="title">Local generation elapsed time</title>',
'<desc id="desc">Separate baseline evaluation, selected evaluation, and selected workflow including development.</desc>',
'<rect width="780" height="185" fill="white"/>',
'<g fill="#0f172a" font-family="system-ui" font-size="15">']
for i,(name,val) in enumerate(bars):
    y=35+42*i
    lines.extend([f'<text x="16" y="{y+15}">{name}</text>',
     f'<rect x="302" y="{y}" width="{val*7:.1f}" height="19" fill="#155e75"/>',
     f'<text x="{312+val*7:.1f}" y="{y+15}">{val:.2f} s</text>'])
lines.extend(['<text x="16" y="170">Summed elapsed time per local model call; excludes setup and qualification.</text>','</g>','</svg>'])
print('\n'.join(lines))
