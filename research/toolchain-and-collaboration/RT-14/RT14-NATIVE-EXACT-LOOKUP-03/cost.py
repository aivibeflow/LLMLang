"""Render four view counts and model cost without attributing it to the evaluator."""
from pathlib import Path
import json
d=json.loads(Path(__file__).with_name("evaluation-summary.json").read_bytes())["totals"]
order=("full","bounded","incomplete","stale")
m=max(d[k]["wall_ns"] for k in order)
svg=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 795 244" role="img" aria-labelledby="tt dd">',
     '<title id="tt">Strict accepted edits and measured model elapsed by RT-14 view</title>',
     '<desc id="dd">Bars show summed model inference wall only; annotations show first and final strict task accepts and actual independent review count.</desc>',
     '<rect width="795" height="244" fill="white"/>','<g font-family="system-ui" font-size="15" fill="#172554">']
for i,k in enumerate(order):
    r=d[k];y=35+43*i;w=315*r["wall_ns"]/m
    svg.extend([f'<text x="14" y="{y+16}">{k}</text>',
        f'<rect x="110" y="{y}" width="{w:.2f}" height="22" fill="#167080"/>',
        f'<text x="{120+w:.2f}" y="{y+16}">{r["wall_ns"]/1e9:.2f} s; strict {r["first_strict"]}→{r["final_strict"]}/8; {r["actual_reviewer_calls"]} reviews</text>'])
svg.extend(['<text x="14" y="220">Elapsed bars exclude the independent CPython reviewer and runtime initialization.</text>','</g>','</svg>'])
print("\n".join(svg))
