"""Run from this directory. Retrospective question and same-source census."""
import csv
import json
import re
import subprocess
from itertools import product
from math import exp, log
from pathlib import Path
from statistics import median

BASE = 'db1d310832140cc7dc2d02759d8a99b6f77031c7'
S = Path('..')
T = S/'TYPED-PROFILES-02'
F = S/'FEATURE-AUDIT-01'
V = S/'VECTOR-COMPATIBILITY-01'
root = Path('../../../..')
original = Path('../../RESEARCH-PROGRAM-OPEN-QUESTIONS-2026-11-19.md')


def read(path):
    return json.loads(path.read_bytes())


def rows(path):
    return list(csv.DictReader(path.read_text().splitlines(), delimiter='\t'))


def expand(expr):
    if "/" in expr:
        return [x for part in expr.split("/") for x in expand(part)]
    if '–' in expr:
        a, b = expr.split('–')
        return [f'{i:03}' for i in range(int(a), int(b)+1)]
    return expr.split('/')


def index():
    features = rows(F/'assessment.tsv')
    interactions = rows(F/'interactions.tsv')
    groups = read(F/'sources.json')
    links = {}
    for line in (root/'FEATURE-REGISTRY.md').read_text().splitlines():
        if line.startswith('| F-'):
            for label in re.findall(r'\[LL-([0-9/–]+)', line):
                for n in expand(label):
                    links.setdefault('LL-'+n, []).append(line.split()[1])
    table = {}
    for line in (S/'ARCHITECTURE-RECOMMENDATIONS.md').read_text().splitlines():
        if not line.startswith('| **LL-'):
            continue
        q = line[4:10]
        direct = [prefix+i for prefix, nums in re.findall(
            r'(F-[A-Z]+-)([0-9/–]+)', line.split('|')[1]) for i in expand(nums)]
        related = [g for g in groups if q in groups[g]['questions']]
        selected = set(direct + links.get(q, []))
        table[q] = dict(prior=direct, registry=links.get(q, []), groups=related,
                        limits=[r for r in features if r['feature'] in selected],
                        interactions=[r['id'] for r in interactions if selected.intersection(r['features'].split(','))],
                        refs={})
    for path in [original, root/'PLAN.md', S/'ARCHITECTURE-RECOMMENDATIONS.md',
                 S/'SCOPED-RECOMMENDATION-REVERSALS.md', S/'NATIVE-BOUNDARY-REVERSALS.md']:
        text = subprocess.check_output(['git','show', BASE+':PLAN.md'],text=True) if path.name=='PLAN.md' else path.read_text()
        for i, line in enumerate(text.splitlines(), 1):
            if line.startswith(('| LL-', '| **LL-', '#### 9.1.')):
                for q in set(re.findall(r'LL-\d{3}', line.split('|')[1] if line.startswith('|') else line)):
                    table[q]['refs'].setdefault(path.name, []).append(i)
    for path in [root/'FEATURE-REGISTRY.md', Path('../../RESEARCH-OPTION-MATRIX-01.md'),
                 Path('../../RESEARCH-DEPENDENCY-MAP.md')]:
        for i, line in enumerate(path.read_text().splitlines(), 1):
            if path.name=='FEATURE-REGISTRY.md' and not line.startswith('- '):
                continue
            for label in re.findall(r'LL-(0[0-9/–]+)',line.replace('–LL-', '–')):
                for n in expand(label):
                    table['LL-'+n]['refs'].setdefault(path.name, []).append(i)
    return table


def tiers(folder):
    grid = {}
    for seed in [37, 91]:
        data = read(folder/f'raw-{seed}.json')['runs']
        cost = {(i//8,r['target'],r['profile']):
                (r['end']-r['start'], sum(v['packet_bytes'] for v in r['rows']))
                for i,r in enumerate(data)}
        for a,w in product([0,0.5,1], repeat=2):
            for skip in [-1,0,1,2,3]:
                def score(c):
                    return exp(sum(z*y*log(median(cost[b,t,c][m]/cost[b,t,'C2'][m]
                                   for b in range(4) if b!=skip))
                                   for t,z in zip('ab',[a,1-a])
                                   for m,y in enumerate([w,1-w])))
                scores = {c:score(c) for c in ['C1','C2','C3','C4']}
                grid.setdefault(f'{a}/{w}', []).append(''.join(
                    c[1] for c in scores if scores[c]<=1.05*min(scores.values())))
    return grid


def collect():
    admissions = {}
    for r in read(T/'census.json'):
        cell = admissions.setdefault(r['variant'], {}).setdefault(r['profile'], [])
        cell.append([r['case'], r['source'], r['answer'].get('error','accept')])
    m = read(V/'matrix.json')
    touched = {n for p in m['projections'].values() for n in p['families']}
    gaps = {k:v['title'] for k,v in m['families'].items() if int(k) not in touched}
    tree = subprocess.check_output(['git','rev-parse',BASE+'^{tree}'],text=True).strip()
    print(json.dumps(dict(tree=tree, questions=index(), admissions=admissions,
                          gaps=gaps, first=tiers(T), replay=tiers(T/'replay')),
                     indent=1, sort_keys=True))


if __name__ == '__main__':
    collect()
