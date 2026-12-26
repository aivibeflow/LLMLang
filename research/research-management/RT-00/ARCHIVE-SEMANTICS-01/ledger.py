"""Index saved outputs only. No linking, disassembly or receipt evaluation."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

here = Path(__file__).resolve().parent
raw = here / 'raw'
run = json.loads((raw / 'run.json').read_bytes())
if run['head'] != '274e707f3a41549b5ee1b613d0c576313626018c':
    raise ValueError('protocol')
for attempt, output in zip(run['attempts'], ['native', 'verdicts'], strict=True):
    if attempt['exit'] != 0 or not 0 < attempt['elapsed_ns'] < 120_000_000_000:
        raise ValueError('execution')
    for suffix in ['.jsonl', '.stderr']:
        name = output + suffix
        if sha256((raw / name).read_bytes()).hexdigest() != attempt[name]:
            raise ValueError(name)

rows = list(map(json.loads, (raw / 'native.jsonl').read_bytes().splitlines()))
results = list(map(json.loads, (raw / 'verdicts.jsonl').read_bytes().splitlines()))
names = ['first', 'raw', 'clean']
phases = ['prime', 'edit', 'repeat', 'replace', 'unoptimized']
if [r['subject'] for r in rows] != [[s, p, a] for s in names for p in phases for a in ('warm', 'fresh')]:
    raise ValueError('membership')
if [s for s, _ in results] != names:
    raise ValueError('streams')
cards = [line.strip('|').split('|') for line in (here / 'protocol.md').read_text().splitlines()
         if line.startswith('|') and line[2:4] == '. ']
if [card[0][0] for card in cards] != list('ABCDEFG'):
    raise ValueError('claim IDs')
groups = [[n] for n in range(1, 11)]
units = dict(A=groups, B=groups, C=groups, D=[[n, n+1] for n in range(1, 11, 2)],
             E=[[3, 7]], F=[[3, 7]], G=[[1, 3], [3, 5], [7, 9]])
claims = []
for statement, source, falsifier, decision in cards:
    key = statement[0]
    streams = {}
    for i, (name, verdicts) in enumerate(results):
        if verdicts[key] is not True:
            raise ValueError('review counterexample')
        streams[name] = dict(supported=verdicts[key], verdict_line=i+1,
                             native_lines=[[10*i+n for n in group] for group in units[key]])
    claims.append(dict(id=key, statement=statement[3:], evidence=source, falsifier=falsifier,
                       decision_and_limit=decision, streams=streams))
print(json.dumps(dict(claims=claims, archive_occurrences=Counter(r['archive'] for r in rows),
                      native_vectors=Counter(str(r['native']) for r in rows),
                      elapsed_ns=sum(a['elapsed_ns'] for a in run['attempts'])), indent=2))
