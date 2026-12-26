"""Check the pinned proposal without importing collect or trusting its roster."""
import csv
import json
import re
import subprocess
import sys
from copy import deepcopy
from pathlib import Path

if not __debug__:
    raise RuntimeError('enable assertions')

base = 'db1d310832140cc7dc2d02759d8a99b6f77031c7'
proposal = '04c90c19b0004080adc34d056dea00234fec18c4'
here = Path.cwd()
s = here.parent
root = s.parents[2]
t = s/'TYPED-PROFILES-02'
f = s/'FEATURE-AUDIT-01'


def pinned(path, rev=base):
    return subprocess.check_output(['git','show',f'{rev}:{path.relative_to(root)}']).decode()


def tab(path, rev=base, sep='\t'):
    return list(csv.DictReader(pinned(path,rev).splitlines(),delimiter=sep))


def key(i):
    return f'LL-{i:03}'


def reconstruct():
    original = s.parent/'RESEARCH-PROGRAM-OPEN-QUESTIONS-2026-11-19.md'
    roster = re.findall(r'^\| (LL-\d+) ',pinned(original),re.M)
    assert roster == [key(i) for i in range(1,28) if i!=25]
    roster += [key(i) for i in (28,29,30)]
    plan = pinned(root/'PLAN.md')
    assert sorted(re.findall(r'^#### 9\.1\.\S+ (LL-\d+) ',plan,re.M)) == roster
    prior = s/'ARCHITECTURE-RECOMMENDATIONS.md'
    scoped = s/'SCOPED-RECOMMENDATION-REVERSALS.md'
    native = s/'NATIVE-BOUNDARY-REVERSALS.md'
    register = pinned(root/'FEATURE-REGISTRY.md')
    assessment = tab(f/'assessment.tsv')
    features = re.findall(r'^\| (F-\S+) ',register,re.M)
    assert len(features)==len(set(features))==len(assessment)==144
    assert set(features)=={r['feature'] for r in assessment}
    groups = json.loads(pinned(f/'sources.json'))
    assert {q for g in groups.values() for q in g['questions']}==set(roster)
    interactions = tab(f/'interactions.tsv')
    assert len(interactions)==44
    result = {}
    for q in roster:
        i = int(q[-3:])
        refs = {}
        for path in (original,root/'PLAN.md',prior,scoped,native):
            lines = [n for n,line in enumerate(pinned(path).splitlines(),1)
                     if line.startswith(('| '+q+' ', '| **'+q)) or
                     (line.startswith('#### 9.1.') and q in line)]
            if lines:
                refs[path.name]=lines
        for n,ids in {301:[1,2],302:range(4,8),303:[8,9],304:[10,11,12,22],
                      305:range(13,21),306:[21],307:[23,24],308:[26,27]}.items():
            if i in ids:
                refs['FEATURE-REGISTRY.md']=[n]
        for n,ids in [(53,[4,5]),(78,[21]),(79,[1,2,3,7,8,21])]:
            if i in ids:
                refs.setdefault('RESEARCH-OPTION-MATRIX-01.md',[]).append(n)
        if i in (26,27):
            refs['RESEARCH-DEPENDENCY-MAP.md']=[424]
        direct = []
        line, = [x for x in pinned(prior).splitlines() if x.startswith('| **'+q)]
        for label in line.split(' · ')[1].split(' |')[0].split(', '):
            prefix, suffix = label.rsplit('-',1)
            for span in suffix.split('/'):
                bounds = span.split('–')
                direct.extend(f'{prefix}-{j:03}' for j in range(int(bounds[0]),int(bounds[-1])+1))
        tokens = ['['+q]
        if i<=3:
            tokens.append('[LL-001–003')
        if 13<=i<=19:
            tokens.append('[LL-013–019')
        if i in [10,11,22]:
            tokens.append('[LL-010/011/022')
        registry = [x.split('|')[1].strip() for x in register.splitlines()
                    if x.startswith('| F-') and any(k in x for k in tokens)]
        ids = set(direct+registry)
        assert ids<=set(features)
        result[q]=dict(refs=refs,prior=direct,registry=registry,
                       limits=[r for r in assessment if r['feature'] in ids],
                       groups=[g for g,v in groups.items() if q in v['questions']],
                       interactions=[r['id'] for r in interactions
                                     if any(x in ids for x in r['features'].split(','))])
    for path,count in [(prior,29),(scoped,6),(native,7)]:
        assert sum(len(r['refs'].get(path.name,[])) for r in result.values())==count
    return result


def evidence():
    v = s/'VECTOR-COMPATIBILITY-01'
    pairs = tab(v/'pairs.csv',sep=',')
    assert [(int(r['a']),int(r['b'])) for r in pairs]==[(a,b) for a in range(1,60) for b in range(a,60)]
    names = json.loads(pinned(v/'matrix.json'))['families']
    gaps = {r['a']:names[r['a']]['title'] for r in pairs if r['a']==r['b']
            and all(r[k]=='U' for k in ('C1','C2','C3','C4','standalone'))}
    assert len(gaps)==45 and all(r['whole_bundle']=='U' for r in pairs)
    req = tab(s/'CANDIDATE-ASPECT-MAP-01/requirements.tsv')
    assert all(r['gap'] and r['next'] for r in req)
    assert len({(r['candidate'],r['aspect']) for r in req})==20
    result = dict(tree='497b97bf93c3b9fb92e2af5417388d16b7274b24',questions=reconstruct(),gaps=gaps)
    for path in t.rglob('*'):
        if path.is_file() and path.suffix in ('.json','.py'):
            assert path.read_text()==pinned(path)
    for name,args in [('first',[]),('replay',['replay'])]:
        raw = subprocess.check_output([sys.executable,'-B','audit.py',*args],cwd=t)
        assert raw.decode()==pinned(t.joinpath(*args,'summary.json'))
        grid = json.loads(raw)['grid']
        assert len(grid)==9 and all(r[0]=='unresolved' for r in grid.values())
        result[name]={k:[''.join(x[-1] for x in tier) for tier in d['tiers']]
                      for k,(_,d) in grid.items()}
    sys.path.insert(0,str(t))
    from oracle import digest, expected
    admissions = {}
    for case,variant,program in json.loads(pinned(t/'sources.json')):
        for c in ('C1','C2','C3','C4'):
            verdict = expected(program,c)
            if variant=='base':
                assert len(verdict['views'])==6 and verdict['views']==expected(program,'C2')['views']
            admissions.setdefault(variant,{}).setdefault(c,[]).append(
                [case,digest(program),verdict.get('error','accept')])
    result['admissions']=admissions
    return result


truth = evidence()
decisions = tab(here/'decisions.tsv',proposal)
assert (here/'decisions.tsv').read_text()==pinned(here/'decisions.tsv',proposal)
assert [r['question'] for r in decisions]==list(truth['questions'])
for r in decisions:
    assert r['case'] in truth['admissions'] and r['gap'] in truth['gaps'] and all(r.values())
data = json.loads(Path('observations.json').read_text())
assert data == truth
for change in ('omit','duplicate','stale','subject','admission','tier'):
    copy = deepcopy(data)
    row = copy['admissions']['alias']['C3']
    if change=='omit':
        del copy['questions']['LL-024']
    elif change=='duplicate':
        row.append(row[0])
    elif change=='stale':
        copy['tree']='prior'
    elif change=='subject':
        row[0][1]=row[1][1]
    elif change=='admission':
        row[0][2]='accept'
    else:
        copy['first']['0/0'][0]='1'
    assert copy!=truth
    print('rejected',change)
print('verified',len(decisions),'questions,',len(truth['gaps']),'gaps, both grids and all admissions')
