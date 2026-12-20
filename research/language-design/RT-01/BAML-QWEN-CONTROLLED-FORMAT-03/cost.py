"""Render actual pooled and route-stop inference costs without adding shared attempts twice."""
import json
from pathlib import Path
data=json.loads(Path(__file__).with_name("evaluation-summary.json").read_bytes())
labels=[("Actual shared pool",data["actual_shared_model"]),("BAML stop rule",data["route_stop_cost"]["baml"]),
        ("Strict stop rule",data["route_stop_cost"]["strict"])]
max_ns=max(r["inference_wall_ns"] for _,r in labels)
colors=["#075985","#0e766e","#7c3aed"]
lines=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 780 218" role="img" aria-labelledby="title desc">',
       '<title id="title">Local inference wall under actual and route-specific stop rules</title>',
       '<desc id="desc">The actual shared pool is not added to the counterfactual route totals.</desc>',
       '<rect width="780" height="218" fill="white"/>',
       '<g font-family="system-ui" font-size="15" fill="#172554">']
for i,(label,r) in enumerate(labels):
    y=36+46*i
    w=r["inference_wall_ns"]*350/max_ns
    lines.extend([f'<text x="14" y="{y+15}">{label}</text>',
       f'<rect x="167" y="{y}" width="{w:.2f}" height="22" fill="{colors[i]}"/>',
       f'<text x="{176+w:.2f}" y="{y+15}">{r["inference_wall_ns"]/1e9:.2f} s, {r["calls"]} calls</text>'])
lines.extend(['<text x="14" y="192">Route bars are overlapping subsets of one real request pool; do not sum them.</text>','</g>','</svg>'])
print("\n".join(lines))
