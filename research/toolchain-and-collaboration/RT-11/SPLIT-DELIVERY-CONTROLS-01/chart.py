#!/usr/bin/env python3
"""Render paired compiler times from the independently derived receipts."""
import html
import json
import sys

inputs = [json.load(open(p)) for p in sys.argv[1:]]
assert len(inputs)==2
rows = [(f"{nest} {label}", v) for nest,p in zip(("plain","inline"),inputs)
        for label,v in sorted(p.items())]
assert len(rows)==12
max_ms=max(v[k] for _,v in rows for k in ("elapsed_edit_ns","elapsed_fresh_ns"))/1e6
width=800
height=75+35*len(rows)
parts=[f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" role="img" aria-label="Compiler elapsed milliseconds per case">','<rect width="100%" height="100%" fill="white"/>',
       '<g fill="#162934" font-family="sans-serif" font-size="12">',
       '<text x="16" y="22" font-size="16">Rust compiler elapsed time, one pair per profile and repetition</text>',
       '<text x="16" y="44">Top bar: first edit. Bottom bar: fresh cache. Milliseconds; ordered controls, not a speed estimate.</text>']
for n,(label,v) in enumerate(rows):
    y=61+35*n
    parts.append(f'<text x="16" y="{y+13}">{html.escape(label)}</text>')
    for j,(k,color) in enumerate((("elapsed_edit_ns","#316886"),("elapsed_fresh_ns","#70818a"))):
        m=v[k]/1e6; nbar=530*m/max_ms
        parts.append(f'<rect x="202" y="{y+14*j}" width="{nbar:.2f}" height="10" fill="{color}"/>')
        parts.append(f'<text x="{207+nbar:.2f}" y="{y+9+14*j}" font-size="10">{m:.1f}</text>')
parts += ["</g>","</svg>"]
print("\n".join(parts))
