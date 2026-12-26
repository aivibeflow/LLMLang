"""Draw the paired block ranges with medians on a common linear axis."""
import json
from pathlib import Path

stats = json.loads(Path(__file__).with_name('summary.json').read_bytes())['stats']
print('<svg xmlns="http://www.w3.org/2000/svg" width="850" height="566" viewBox="0 0 850 566">')
print('<title>Wall time relative to C2 by replay and cancellation target</title>')
print('<rect width="100%" height="100%" fill="white"/><g fill="#193145" font-family="sans-serif" font-size="14">')
print('<text x="24" y="25" font-size="17">Time through publication / C2   ·   four paired blocks per row</text>')
print('<text x="24" y="50">Each sweep publishes 24 inputs × six deliveries. Lines span extrema. Dots mark medians.</text>')
for i in range(6,19,2):
    x = 195+(i-6)*39
    print(f'<path d="M{x} 82v460" stroke="{"#566" if i==10 else "#ddd"}"/>')
    print(f'<text x="{x}" y="76" text-anchor="middle">{i/10:.1f}</text>')
for i,(target,c,lo,mid,hi,_) in enumerate(stats):
    y = 99+27*i+9*(i//4)
    assert .6 <= lo <= mid <= hi <= 1.8
    print(f'<text x="23" y="{y+5}">{37 if i<8 else 91}   /   {target}   /   {c}</text>')
    print(f'<path d="M{390*lo-39:.2f} {y}H{390*hi-39:.2f}" stroke="#177576" stroke-width="3"/>')
    print(f'<circle cx="{390*mid-39:.2f}" cy="{y}" r="5"/>')
    print(f'<text x="707" y="{y+5}">{mid:.3f}×</text>')
print('</g></svg>')
