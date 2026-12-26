"""Render measured inference wall separating live optimization from held-out evaluation."""
from pathlib import Path
import json
d=json.loads(Path(__file__).with_name("evaluation-summary.json").read_bytes())
cv=d["cost_by_arm"]
series=[("Original",cv["baseline"]["wall_ns"],0),("COPRO-selected",cv["selected"]["wall_ns"],d["optimization_cost"]["wall_ns"])]
scale=414/max(ev+dev for _,ev,dev in series)
lines=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 775 172" role="img" aria-labelledby="title detail">',
       '<title id="title">Native inference with development optimization accounted separately</title>',
       '<desc id="detail">Blue rectangles represent held-out first and repair calls. Orange is one real Qwen candidate proposal and every actual candidate score call on development.</desc>',
       '<rect width="775" height="172" fill="white"/>','<g font-family="system-ui" font-size="15" fill="#172554">']
for i,(k,ev,dev) in enumerate(series):
    y=33+47*i
    lines.extend([f'<text x="16" y="{y+16}">{k}</text>',
          f'<rect x="145" y="{y}" width="{ev*scale:.2f}" height="22" fill="#1d4ed8"/>',
          f'<rect x="{145+ev*scale:.2f}" y="{y}" width="{dev*scale:.2f}" height="22" fill="#b45309"/>',
          f'<text x="{155+(ev+dev)*scale:.2f}" y="{y+16}">{(ev+dev)/1e9:.2f} s</text>'])
lines.extend(['<text x="16" y="147">Blue: held-out model calls including repairs. Orange: all real optimization calls.</text>','</g>','</svg>'])
print("\n".join(lines))
