"""Render the measured policy admission matrix directly from verified attempts."""
from pathlib import Path
import json
records = json.loads(Path(__file__).with_name('census.json').read_bytes())
names = list(dict.fromkeys(r['variant'] for r in records))
print('<svg xmlns="http://www.w3.org/2000/svg" width="770" height="605" viewBox="0 0 770 605">')
print('<title>Admission outcomes for all registered sources</title>')
print('<rect width="770" height="605" fill="white"/><g font-family="sans-serif" font-size="15" fill="#1d3649">')
print('<text x="15" y="25">Each cell covers 16 programs. Refusals show the failed obligation.</text>')
for j,c in enumerate(['C1','C2','C3','C4']):
    x=180+145*j
    print(f'<text x="{x+52}" y="58">{c}</text>')
    for i,name in enumerate(names):
        y=70+31*i
        if j==0:
            print(f'<text x="15" y="{y+19}">{name}</text>')
        cells=[r['answer'].get('error','admit') for r in records if r['variant']==name and r['profile']==c]
        assert len(cells)==16 and len(set(cells))==1
        color='#ccecdf' if cells[0]=='admit' else '#fce4cd'
        print(f'<rect x="{x}" y="{y}" width="140" height="28" fill="{color}"/>')
        print(f'<text x="{x+70}" y="{y+19}" text-anchor="middle">{cells[0]}</text>')
print('</g></svg>')
