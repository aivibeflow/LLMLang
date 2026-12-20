"""Replot the two non-interchangeable RT-13 timing intervals."""
from html import escape
import json
from pathlib import Path
import sys

def render(e):
    rows=[]
    for title,key in [("Native whole process (ms)","nativeProcess"),
                      ("AArch64 guest warm batch (ms)","guestWarm")]:
        values=e[key]
        if not values:
            continue
        rows.append(f'<text x="8" y="{(len(rows)+1)*20}" class="title">{escape(title)}</text>')
        scale=420/max(v["max_ns"] for v in values.values())
        for name,v in values.items():
            y=(len(rows)+1)*20
            l,m,h=(v[k]*scale+220 for k in ("min_ns","median_ns","max_ns"))
            rows.append(f'<text x="8" y="{y}">{escape(name)}</text>'
                        f'<line x1="{l:.2f}" x2="{h:.2f}" y1="{y-5}" y2="{y-5}"/>'
                        f'<circle cx="{m:.2f}" cy="{y-5}" r="4"/>'
                        f'<text x="650" y="{y}">{v["min_ns"]/1e6:.2f} / {v["median_ns"]/1e6:.2f} / {v["max_ns"]/1e6:.2f} (n={v["n"]})</text>')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="890" height="{(len(rows)+1)*20}" '
            'role="img" aria-label="Separate process and emulated warm timings, minimum median maximum">'
            '<style>text{font:13px sans-serif} .title{font-weight:bold} line{stroke:#444;stroke-width:2} circle{fill:#145DA0}</style>'
            +''.join(rows)+'</svg>')

if __name__=="__main__":
    print(render(json.loads(Path(sys.argv[1]).read_bytes())))
