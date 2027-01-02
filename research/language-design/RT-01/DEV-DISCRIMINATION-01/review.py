"""Audit actual exports and independently reduce blinded judgments."""
import csv
import json
import re
import sys
from collections import Counter
from hashlib import sha256
from pathlib import Path

HERE = Path(__file__).resolve().parent
TASKS = HERE.parents[3] / 'agent-test-tasks'
sys.path.insert(0,str(TASKS))
from assignment import brief


def verify(test, message):
    if not test:
        raise ValueError(message)


def audit(out):
    with (HERE / 'probes.tsv').open() as f:
        probes = list(csv.DictReader(f, delimiter='\t'))
    key = json.loads((out / 'key.json').read_bytes())
    subjects = [f'T{i:02}' for i in range(1,70)]
    verify([x['task'] for x in key] == subjects == [x['task'] for x in probes], 'subject list')
    verify(sorted(p.name for p in (out / 'public').iterdir()) == subjects, 'packet files')
    for row, p in zip(key,probes):
        task = row['task']
        raw = (out / 'public' / task).read_bytes()
        verify(sha256(raw).hexdigest() == row['card'] and row['bytes'] == len(raw), task)
        exports = [brief(task,r).encode() for r in (range(1,6) if task == 'T30' else [None])]
        verify([sha256(e).hexdigest() for e in exports] == row['releases'], task)
        verify(raw.startswith(exports[0]) and p['anchor'].encode() in exports[0],task)
        suffix = raw[len(exports[0]):].splitlines()
        verify(suffix[0:2] == [b'', b'Independent starter review. For this fixture, which observation is required? '
            b'Give A, B, ambiguous or unavailable. Cite the operative rule, necessary initial '
            b'conditions and any missing starter dependency. Do not repair the task.'] and len(suffix)==3, task)
        fixture,a,b = json.loads(raw.splitlines()[-1])
        verify(fixture == p['fixture'] and a != b and {a,b} == {p['required'],p['forbidden']}, task)
        verify(row['answer'] == ('A' if a == p['required'] else 'B'), task)
    slots = json.loads((out / 'requests.json').read_bytes())
    verify(len(slots) == 690, 'design count')
    text = (TASKS / 'VARIANTS.md').read_text()
    for i,t in enumerate(subjects):
        left,right = re.findall(r'^\| '+t+r' \| (.*) \| (.*) \|$',text,re.M)[0]
        for j,item in enumerate(slots[10*i:10*i+10]):
            verify(item['cell'] == f'{t}-{j+1:02}' and item['task'] == t and
                   item['change'] == left.split(', ')[j//2] and item['condition'] == right.split(' or ')[j%2], t)
    return key


def score(key, first, second):
    counts = Counter()
    for batch in (first,second):
        verify([r['card'] for r in batch] == [k['card'] for k in key], 'detached assessment')
        for r in batch:
            verify(r['choice'] in ('A','B','ambiguous','unavailable') and
                   r['starter'] in ('ready','missing','inconsistent') and
                   r['reason'].strip() and r['source'].strip(), 'unsupported judgment')
    for k,a,b in zip(key,first,second):
        result = 'disputed' if a['choice'] != b['choice'] else a['choice']
        if result in ('A','B'):
            result = 'supported' if result == k['answer'] else 'contradicted'
        counts[result] += 1
        if a['starter'] == b['starter'] == 'ready':
            counts['starter_agreement'] += 1
            counts['ready_and_supported'] += int(result == 'supported')
    return dict(counts)


if __name__ == '__main__':
    roster = audit(Path(sys.argv[1]))
    if len(sys.argv) == 2:
        print('public subjects checked')
    else:
        results = []
        for path, lock in (sys.argv[2:4],sys.argv[4:6]):
            raw = Path(path).read_bytes()
            verify(sha256(raw).hexdigest() == lock, 'review pin')
            results.append(json.loads(raw))
        print(json.dumps(score(roster,*results),sort_keys=True))
