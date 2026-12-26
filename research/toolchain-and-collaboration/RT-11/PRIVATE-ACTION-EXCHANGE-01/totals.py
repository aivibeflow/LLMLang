"""Summarize recorded costs and outcomes without running the study or its audit."""
from collections import Counter
import gzip
import json
from pathlib import Path

here = Path(__file__).resolve().parent
commands = [json.loads(line) for line in (here / 'commands.jsonl').read_text().splitlines()]
print('outer ns', [(c['stage'], c['elapsed_ns'], c['exit']) for c in commands])
print('total outer ns', sum(c['elapsed_ns'] for c in commands))
for name, line in zip(('first', 'replay'), (here / 'audit.jsonl').read_text().splitlines(), strict=True):
    with gzip.open(here / (name + '.json.gz')) as stream:
        data = json.load(stream)
    print(name, 'setup and total ns', data['setup_ns'], data['elapsed_ns'])
    print('decisions', Counter(e['decision'] for r in data['rows'] for e in r['broker']))
    print('partitions', json.loads(line)['encodings'])
    pairs = list(zip(data['rows'][::2], data['rows'][1::2], strict=True))
    for index in (0, 1):
        rows = [pair[index] for pair in pairs]
        print(rows[0]['role'], 'launches', sum(len(r['physical']) for r in rows),
              'prep and RPC ns', sum(r['provision_ns'] for r in rows), sum(r['rpc_ns'] for r in rows))
        hit_rows = [pair[index] for pair in pairs if pair[0]['broker'] and pair[0]['broker'][0]['decision'] == 'hit']
        print('hit-phase RPC ns', sum(r['rpc_ns'] for r in hit_rows))
    for a, b in pairs:
        print(a['phase'], 'prep and RPC ns for exchange then cold',
              *(r[k] for r in (a, b) for k in ('provision_ns', 'rpc_ns')))
        if 'probe' in a:
            print('probe and ELF', a['probe']['stdout'].strip(),
                  *(v['sha256'] for k, v in a['products'].items() if k.endswith('.so')))
