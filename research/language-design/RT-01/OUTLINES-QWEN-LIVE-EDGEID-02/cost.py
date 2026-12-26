"""Render actual native decode cost and nested allowed-index/argmax cost."""
from pathlib import Path
import json
data=json.loads(Path(__file__).with_name("evaluation-summary.json").read_bytes())["costs"]
maximum=max(v["wall_ns"] for v in data.values())
lines=['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 790 181" role="img" aria-labelledby="title desc">',
'<title id="title">Native Qwen inference and nested constraint time</title>',
'<desc id="desc">The Outlines constraint implementation runs inside the full inference timer, not in addition to it.</desc>',
'<rect width="790" height="181" fill="white"/>',
'<g font-family="system-ui" font-size="15" fill="#172554">']
for i,(k,label) in enumerate((("typed","Typed schema"),("handwritten","Handwritten"))):
    y=39+i*46
    r=data[k]
    full=r["wall_ns"]*430/maximum
    forward=(r["prefill_ns"]+r["decode_ns"])*430/maximum
    matcher=r["constraint_ns"]*430/maximum
    lines.extend([f'<text x="15" y="{y+15}">{label}</text>',
          f'<rect x="129" y="{y}" width="{full:.2f}" height="22" fill="#cbd5e1"/>',
          f'<rect x="129" y="{y}" width="{forward:.2f}" height="22" fill="#1d4ed8"/>',
          f'<rect x="{129+forward:.2f}" y="{y}" width="{matcher:.2f}" height="22" fill="#b45309"/>',
          f'<text x="{140+full:.2f}" y="{y+15}">{r["wall_ns"]/1e9:.2f} s</text>'])
lines.extend(['<text x="15" y="152">Blue: native forward. Orange: index and restricted argmax. Gray: remaining wall.</text>','</g>','</svg>'])
print("\n".join(lines))
