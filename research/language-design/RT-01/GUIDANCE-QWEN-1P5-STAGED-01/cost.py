"""Render the exact held-out costs, not a speedup claim."""
import json
from pathlib import Path
r=json.loads(Path(__file__).with_name('evaluation-summary.json').read_bytes())['arms']
out=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 710 155" role="img" aria-labelledby="title desc">',
'<title id="title">Whole and staged held-out elapsed time</title>',
'<desc id="desc">Eight actual local Qwen tasks per arm, with native decode time nested inside route time.</desc>',
'<rect width="710" height="155" fill="white"/>',
'<g font-family="system-ui" font-size="15" fill="#0f172a">']
scale=400/(max(x['wall_ns'] for x in r.values())/1e9)
for i,name in enumerate(('whole','staged')):
    y=26+42*i
    total=r[name]['wall_ns']/1e9
    native=r[name]['native_wall_ns']/1e9
    out.extend([f'<text x="18" y="{y+16}">{name.capitalize()}</text>',
     f'<rect x="150" y="{y}" width="{total*scale:.1f}" height="20" fill="#bae6fd"/>',
     f'<rect x="150" y="{y}" width="{native*scale:.1f}" height="20" fill="#075985"/>',
     f'<text x="{160+total*scale:.1f}" y="{y+16}">{total:.2f} s</text>'])
out.extend(['<text x="18" y="142">Dark: native decode time. Total: full route. Setup and controls excluded.</text>','</g>','</svg>'])
print('\n'.join(out))
