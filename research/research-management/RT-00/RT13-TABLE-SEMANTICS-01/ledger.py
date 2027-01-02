"""Index only the preserved measurement and independent check outputs."""
from pathlib import Path
from hashlib import sha256
import json

raw = Path(__file__).resolve().parent / 'raw'
run = json.loads((raw/'run.json').read_bytes())
if run['head'] != 'f4553436563820b2cc6cac5e64671a258b2ce10a' or len(run['runs']) != 3:
    raise ValueError('protocol')
for step in run['runs']:
    if step['exit'] or step['elapsed_ns'] > 120_000_000_000:
        raise ValueError(step)
    for name, digest in step.items():
        if '.' in name and sha256((raw/name).read_bytes()).hexdigest() != digest:
            raise ValueError(name)
data = json.loads((raw/'tables.json').read_bytes())
groups = data['groups']
ledger = {'elapsed_ns': sum(r['elapsed_ns'] for r in run['runs'])}
for key, digest in data['inputs'].items():
    n = 70 if key == 'd' else 2976 if key.startswith('m') else 120
    ledger['R/'+key] = [n, digest]
    fields = ['elapsed_ns'] if n != 120 else ['process_ns','jit_ns','child_peak_kib','outside_ns']
    for field in fields:
        ledger[f'V/{key}/{field}'] = n
for work, value in data['checksums'].items():
    for adapter in groups[work][0]:
        ledger[f'K/{work}/{adapter}'] = [7, value]
for group, (basic, pairs) in groups.items():
    for profile, stats in basic.items():
        ledger[f'M/{group}/{profile}'] = stats
    for pair, (summary, parts) in pairs.items():
        a, b = pair.split('/')
        gap = basic[a][3] - basic[b][3]
        direction = (gap > 0) - (gap < 0)
        counts = list(map(len, parts))
        if sum(counts) != summary[0] or len(set().union(*parts)) != summary[0]:
            raise ValueError(pair)
        contrary = sorted(k for i, keys in enumerate(parts, -1) if i != direction for k in keys)
        ledger[f'P/{group}/{pair}'] = dict(marginal_gap10=gap, paired10=summary[3],
            same_direction=direction == (summary[3] > 0)-(summary[3] < 0),
            counts=counts, strict=not contrary if direction else None,
            first_exception=contrary[0] if direction and contrary else None)
for key, cells in json.loads((raw/'printed.json').read_bytes()).items():
    labels = ['median','minimum','maximum'] if key.split('/')[0] in data['checksums'] else ['median','p10','p90']
    for stat, cell in zip(labels, cells):
        ledger[f'T/{key}/{stat}'] = cell
for work in data['checksums']:
    for adapter in ['c','cpp','rust','go']:
        values = groups[work][0]
        gap = values[adapter][3] - values['native-runtime'][3]
        ledger[f'I/{work}/{adapter}'] = [gap, gap > 0 if adapter == 'go' else abs(gap) <= 5242880]
for name in ['fresh.process','fresh.rss','builds-paused.first','builds-paused.later',
             'concurrent.first','concurrent.later']:
    values = groups[name][0]
    ranks = [(4,2)] if name.startswith('fresh') else [(3,3)]
    if name.startswith('builds-paused'):
        ranks += [(2,2),(4,4)]
    for a in ['cranelift-none','cranelift-speed']:
        for b in ['llvm-O0','llvm-O3']:
            for i,j in ranks:
                gap = values[a][i]-values[b][j]
                ledger[f'I/{name}/{a}/{b}/{i}-{j}'] = [gap, gap < 0]
print(json.dumps(ledger, sort_keys=True, indent=2))
