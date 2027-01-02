"""Organiser-only calibration reference. Never loaded by a producer."""
import json
from pathlib import Path
here=Path(__file__).resolve().parent
fixture=json.loads((here/'qualification.json').read_bytes())
ns={}
exec(compile(fixture['body'],'glass-frozen.py','exec'),ns)
def required(n,rush):
    return (n,0) if n <= (4 if rush else 2) else ((4,n-4) if rush else (2,n-2))
def supplied(n,rush):
    kept=sorted((n,3 if rush else 2))[0]
    return kept,n-kept
rows=[]
for n in range(7):
    for rush in (False,True):
        want=required(n,rush)
        rows.append({'n':n,'rush':rush,'required':want,
                     'project':ns['rack'](n,rush),'candidate':supplied(n,rush)})
print(json.dumps(rows,separators=(',',':'),sort_keys=True))
