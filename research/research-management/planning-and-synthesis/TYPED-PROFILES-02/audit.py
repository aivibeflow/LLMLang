"""Verify frozen inputs, complete typed receipt roster, publications and sensitivity."""
from collections import Counter
from copy import deepcopy
from hashlib import sha1
from itertools import product
import json
from math import prod
from pathlib import Path
import runpy
import subprocess
import sys

from oracle import digest, encode, envelope, expected

if not __debug__:
    raise RuntimeError('checks required')
H = Path(__file__).resolve().parent
ROOT = H.parents[3]
REG = '27e53155c56ad0c1c14a1c1f4153c3c02f4f99d0'
ROUTES = ['C1','C2','C3','C4']
P = json.loads((H/'protocol.json').read_bytes())
design = json.loads((H.parent/P['prior'][1]).read_bytes())
sources = json.loads((H/'sources.json').read_bytes())


def pins():
    def exact(path, commit):
        relative = path.relative_to(ROOT)
        assert path.read_bytes()==subprocess.check_output(['git','show',f'{commit}:{relative}'],cwd=ROOT)
    for f in P['inputs']+['protocol.json']:
        exact(H/f,REG)
    for f in P['prior']+['COMPILED-DELIVERIES-01/audit.py',
                        'END-TO-END-FIXED-ORDER-PUBLICATION-01/protocol.json']:
        exact(H.parent/f,P['base'])
    for f in ('run.py','oracle.py','profiles.py'):
        exact(H/f,'d1de576be88599e1862c039f8b7ff8a40130d148')
    assert subprocess.check_output([sys.executable,'-B',str(H/'freeze.py')])==(H/'sources.json').read_bytes()


def roster():
    rows = []
    for i,name,p in sources:
        for c in ROUTES:
            answer = expected(p,c)
            row = dict(case=i,variant=name,profile=c,source=digest(p),answer=answer)
            if c=='C3' and 'error' in answer:
                row['wire']=answer
            rows.append(encode(row))
    return rows


def match(records, required):
    assert len(records)==len(required)==1088
    for x,y in zip(records,required,strict=True):
        assert encode(x)==y


def controls(records, required):
    for change in ['omitted','duplicate','source','verdict','obligation','trace','schedule','wire']:
        bad = list(records)
        bad[0] = deepcopy(records[0])
        answer = bad[0]['answer']
        if change=='omitted':
            bad.pop()
        elif change=='duplicate':
            bad[-1]=bad[0]
        elif change=='source':
            bad[0]['source']=bad[4]['source']
        elif change=='verdict':
            bad[0]['answer']={'error':'impure'}
        elif change=='obligation':
            answer['proof']['plan'].pop()
        elif change=='trace':
            answer['views']['abx'][0][5]='returned'
        elif change=='wire':
            idx = next(i for i,row in enumerate(bad) if 'wire' in row)
            bad[idx]=dict(bad[idx],wire={'error':'wrong'})
        else:
            # A single sender-order witness cannot satisfy C3.
            bad[2]=deepcopy(bad[2])
            bad[2]['answer']['views'].pop('xba')
        try:
            match(bad,required)
        except AssertionError:
            continue
        raise AssertionError(change)


def object_id(tag,body):
    return sha1(tag+b' '+str(len(body)).encode()+b'\0'+body).digest()


def receipt(p,c):
    packet = envelope(p,c)
    data = encode(packet)
    blob = object_id(b'blob',data)
    tree = object_id(b'tree',b'100644 evidence.json\0'+blob)
    return dict(subject=digest(p),tree=tree.hex(),blob=blob.hex(),packet_bytes=len(data))


def timings(raw,seed):
    assert raw['registration']==REG and raw['seed']==seed
    assert raw['inputs']=={f:digest((H/f).read_text())
                           for f in ('run.py','profiles.py','oracle.py','census.json')}
    direction = 1 if seed==37 else -1
    sequence = [(i,t,c) for i,b in enumerate(design['blocks'][::direction])
                for t in 'ab'[::direction] for c in b]
    costs = {}
    previous = 0
    for (i,t,c),run in zip(sequence,raw['runs'],strict=True):
        assert (run['target'],run['profile'])==(t,c)
        assert previous<run['start']<run['end']
        previous=run['end']
        rows = [receipt(p,c) for _,v,p in sources if v=='base' and p['target']==t]
        assert len(rows)==8 and run['rows']==rows
        costs[i,t,c] = (previous-run['start'],sum(x['packet_bytes'] for x in rows))
    return costs


def analyze(samples):
    rank = runpy.run_path(str(H.parent/'COMPILED-DELIVERIES-01/audit.py'))['rank']
    grid = {}
    for a,w in product([0,.5,1],repeat=2):
        leader,detail = rank(samples,a,w)
        independent = []
        for costs in samples:
            for omit in [-1,0,1,2,3]:
                def center(t,c,m):
                    values = sorted(costs[b,t,c][m]/costs[b,t,'C2'][m] for b in range(4) if b!=omit)
                    return (values[1]+values[-2])/2
                ratios = {c:prod((center(t,c,0)**w*center(t,c,1)**(1-w))**share
                                 for t,share in [('a',a),('b',1-a)]) for c in ROUTES}
                independent.append([c for c in ROUTES if ratios[c]/min(ratios.values())<=1.05])
        assert detail['tiers']==independent
        winners = set(c for tier in independent for c in tier)
        assert leader==(next(iter(winners)) if len(winners)==1 else 'unresolved')
        grid[f'{a}/{w}'] = [leader,detail]
    missing = {axis:rank(samples,.5,.5,{axis:(.1,{})})[0] for axis in
               ['clarity','assurance','expressiveness','simplicity','agent','incremental',
                'runtime','interop','security','evolution']}
    assert set(missing.values())=={'withheld'}
    equal = {k:(1,1) for k in samples[0]}
    assert rank([equal,equal],.5,.5)[1]['tiers']==[ROUTES]*10
    equal.popitem()
    assert rank([equal,samples[1]],.5,.5)[0]=='withheld'
    ranges = []
    for s in samples:
        for t,c in product('ab',ROUTES):
            ratios = sorted(s[b,t,c][0]/s[b,t,'C2'][0] for b in range(4))
            ranges.append([t,c,ratios[0],sum(ratios[1:3])/2,ratios[-1],s[0,t,c][1]])
    return dict(grid=grid,missing=missing,ranges=ranges,
                total_ns=sum(pair[0] for s in samples for pair in s.values()))


def main(folder):
    pins()
    records = json.loads((H/'census.json').read_bytes())
    required = roster()
    match(records,required)
    controls(records,required)
    samples = []
    for seed in (37,91):
        raw = json.loads((folder/f'raw-{seed}.json').read_bytes())
        samples.append(timings(raw,seed))
        del raw['runs'][0]['rows'][0]
        try:
            timings(raw,seed)
        except AssertionError:
            continue
        raise AssertionError('missing publication accepted')
    results = analyze(samples)
    matrix = {}
    for c in ROUTES:
        subset = [r for r in records if r['profile']==c]
        matrix[c] = dict(statuses=Counter(r['answer'].get('error','accepted') for r in subset),
                         traces=sum(len(r['answer'].get('views',{})) for r in subset))
    results['admissions'] = matrix
    print(json.dumps(results,indent=2))


if __name__=='__main__':
    main(Path(sys.argv[1]) if len(sys.argv)>1 else H)
