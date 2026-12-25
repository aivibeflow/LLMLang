"""Run after comparing phases.csv with audit_edit.py."""
import csv
import json
from statistics import median
from audit_edit import HERE, load


def ranges(xs):
    return [min(xs), median(xs), max(xs)]


with (HERE / 'phases.csv').open() as file:
    rows = list(csv.DictReader(file))

for group in ['observer', 'stock', 'pp-observer', 'pp-stock']:
    entries = {x['label']: x for x in rows if x['capture'] == group}
    assert len(entries) == 94
    print(group, 'sum ns, bytes, counts', {
        name: sum(int(x[name] or 0) for x in entries.values())
        for name in ('wall', 'generator', 'body_encoding', 'composition_encoding',
                     'solver', 'bpl', 'smt', 'verdicts_hits', 'verdicts_misses',
                     'generation_hits', 'generation_misses') if any(x[name] for x in entries.values())})
    print('RSS KiB min median max', ranges([int(x['rss_kib']) for x in entries.values()]))
    for phase in ('first', 'repeat'):
        deltas = [int(x['wall']) - int(entries[k.replace('/edit/', '/fresh/')]['wall'])
                  for k, x in entries.items() if k.endswith('/edit/'+phase)]
        assert len(deltas) == 12
        print(phase, 'edit minus fresh ns min median max', ranges(deltas))
    if group == 'pp-observer':
        for k, x in entries.items():
            if k.startswith('main/3/'):
                print(k, *[round(int(x[f])/1e6, 4) if x[f] else '-' for f in
                           ('wall','generator','body_encoding','solver')], x['rss_kib'])

for route in ('why3', 'z3'):
    runs = [x for x in load('detached')['rows'] if x['route'] == route]
    print(route, 'total ns', sum(x['total_ns'] for x in runs), 'bytes', sum(len(x['wire']) for x in runs),
          'peak KiB', max(x['peak_kib'] for x in runs),
          'median ns', {k: median(x[k] for x in runs) for k in
                        ('generation_ns','encoding_ns','command_ns','total_ns')})

for phase in ('construct', 'reuse'):
    proofs = [x for x in json.loads((HERE/'reflect.json').read_text()) if x['phase'] == phase]
    print(phase, 'total ns', sum(x['total_ns'] for x in proofs), 'check ns min median max',
          ranges([x['check_ns'] for x in proofs]))
