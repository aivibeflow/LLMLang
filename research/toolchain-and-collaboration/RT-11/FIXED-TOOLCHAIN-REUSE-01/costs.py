"""Render descriptive totals from the archived trial and command receipts."""
import gzip
import json
from pathlib import Path

here = Path(__file__).resolve().parent
commands = [json.loads(line) for line in (here / 'commands.jsonl').read_text().splitlines()]
print('Outer seconds', [(c['stage'], c['elapsed_ns'] / 1e9) for c in commands])
print('Total seconds', sum(c['elapsed_ns'] for c in commands) / 1e9)
print('| Series | Arm | Launches | Hits | Refusals | Archive ms | RPC ms | Key ms | Restore ms | Miss ms | rustc ms |')
print('| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |')
for name in ('first', 'replay'):
    with gzip.open(here / (name + '.json.gz')) as stream:
        data = json.load(stream)
    for arm in ('warm', 'fresh'):
        rows = [r for r in data['rows'] if r['role'] == arm]
        events = [e for r in rows for e in r['timing']]
        def matching(step):
            return [e['elapsed_ns'] for e in events if e['step'].split('/')[0] == step]
        counts = [sum(len(r['launches']) for r in rows), len(matching('hit')),
                  sum(r['verdict'] == 'refused' for r in rows)]
        ns = [sum(r['archive_ns'] or 0 for r in rows), sum(r['rpc_ns'] for r in rows)]
        ns.extend(sum(matching(s)) for s in ('key', 'hit', 'miss', 'rustc'))
        print('', name, arm, *counts, *(f'{t / 1e6:.3f}' for t in ns), '', sep=' | ')
for name in ('first', 'replay'):
    with gzip.open(here / (name + '.json.gz')) as stream:
        data = json.load(stream)
    print(name, 'setup and total seconds', data['setup_ns'] / 1e9, data['total_ns'] / 1e9)
    for a, b in zip(data['rows'][::2], data['rows'][1::2], strict=True):
        print(a['phase'], 'RPC ms warm/fresh', *(round(r['rpc_ns'] / 1e6, 3) for r in (a, b)))
