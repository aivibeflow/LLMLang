"""Check independent tree and interval populations before testing corruptions."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from subprocess import check_output
import json,sys,history

import controls
from check import batch

BASE='6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRE='ae726de8ed5cb63e5949df1518b53cf51abb6982'
ROOT='research/runtime-and-systems/'
D='research/research-management/RT-00/'
HERE=Path(__file__).resolve().parent
if not __debug__:
    raise RuntimeError('enable assertions')


def sha(b):
    return sha256(b).hexdigest()


def git(*args):
    return check_output(['git',*args])


def rosters(j):
    index=list(map(json.loads,git('show',PRE+':'+D+'CLAIM-INVENTORY-01/inventory.jsonl').splitlines()))
    assert j['base']==BASE and j['previous']==PRE
    direction={r[1]:r for r in index if r[1].startswith(ROOT)}
    actual={}
    for record in git('ls-tree','-rlz',BASE,'--',ROOT).split(b'\0')[:-1]:
        meta,path=record.split(b'\t')
        _,typ,oid,size=meta.split()
        assert typ==b'blob'
        actual[path.decode()]=(oid.decode(),int(size))
    assert actual=={p:(r[2],r[3]) for p,r in direction.items()} and len(actual)==1385
    outside=Counter()
    for group,p,_,_,status,_,_,_,ranges in index:
        name=group.split('/')[0]
        if name in ('formal-verification','language-design','research-management','toolchain-and-collaboration','runtime-and-systems'):
            continue
        if ranges or status=='artifact-pending':
            outside[name,status]+=1
            outside[name,'lines']+=sum(b-a+1 for a,b in ranges or [])
    assert outside==Counter({(k,f):v for k,c in j['outside'].items() for f,v in c.items()})
    assert sum(map(Counter,j['outside'].values()),Counter())==dict(pending=373,partial=28,lines=32960,**{'artifact-pending':1600})
    objects=batch([oid for oid,_ in actual.values()]+[r[4] for r in j['external']])
    files={p:objects[oid][1] for p,(oid,_) in actual.items()}
    for p,route,h,k,o,x in j['external']:
        assert sha(objects[o][1])==x and k.endswith(route[-1])
        assert git_id[k]==o
    return direction,files


def check(j,direction,files):
    docs=j['documents']
    assert len(docs)==230 and {d['path'] for d in docs}=={p for p,r in direction.items() if r[8]}
    prior=j['retained']['row']
    assert prior==direction[ROOT+'RT-38/PC99-SMP-HANDOFF-01/REPORT.md'] and prior[4]=='new'
    assert j['retained']['contexts']==['RT-38/PC99-SMP-HANDOFF-01']
    assert len(prior[6])==15 and {n for _,_,lo,hi in prior[6] for n in range(lo,hi+1)}==set(range(1,134))
    seen=set(j['retained']['contexts'])
    scopes=Counter()
    for n,d in enumerate(docs,1):
        p=d['path']
        r=direction[p]
        assert n==d['id'] and d['blob']==r[2] and d['digest']==sha(files[p]) and d['prior']==r[6]
        assert all(d[k].strip() for k in ('claim','scope','decision','outcome','falsifier'))
        assert d['outcome']==controls.CHECKS.get(n,'Source matched, no independent execution')
        ls=files[p].decode().splitlines()
        old={i for _,_,a,b in r[6] for i in range(a,b+1)}
        spans=Counter()
        for a,b,h in d['spans']:
            assert 1<=a<=b<=len(ls) and h==sha('\n'.join(ls[a-1:b]).encode())
            spans.update(range(a,b+1))
        assert spans==Counter(set(range(1,len(ls)+1))-old)
        for facet in d.get('facets',[]):
            a,b=facet['start'],facet['end']
            assert set(range(a,b+1))<=spans.keys() and all(facet.values())
            assert sha('\n'.join(ls[a-1:b]).encode())==facet['sha256']
            scopes['facets']+=1
        scopes['lines']+=len(spans)
        scopes['prior']+=len(r[6])
        for k in d['contexts']:
            assert k in j['packages'] and (p.startswith(ROOT+k+'/') or k.split('/')[1] in files[p].decode())
            seen.add(k)
        for line,target,oid,anchor in d['links']:
            assert line in spans and git_id[target]==oid
    assert scopes==dict(lines=15431,prior=68,facets=36)
    assert seen==set(j['packages']) and len(seen)==189
    paths=[]
    for k,entries in j['packages'].items():
        for p,oid,size,h in entries:
            assert p==ROOT+k or p.startswith(ROOT+k+'/')
            assert (oid,size,h)==(direction[p][2],len(files[p]),sha(files[p]))
            paths.append(p)
    assert len(paths)==1154 and set(paths)=={p for p,r in direction.items() if r[4]=='artifact-pending'}
    assert len(j['references'])==641 and len(j['external'])==121
    for row in j['references']+j['external']:
        p,route,h,k,*rest=row
        value=json.loads(files[p])
        for field in route:
            value=value[field]
        assert value==h
        if len(rest)==1:
            assert sha(files[k])==rest[0]
    assert all(r[2]==r[-1] for r in j['references']+j['external'])
    labels=set()
    assert len(j['outside_join'])==117
    cache={}
    for row in j['references']+j['external']+j['outside_join']:
        p,route,h=row[:3]
        if p not in cache:
            cache[p]=json.loads(files[p])
        current=cache[p]
        for field in route:
            current=current[field]
        assert current==h and (p,tuple(route)) not in labels
        labels.add((p,tuple(route)))
    assert len(labels)==879


def mutation_tests(data,rows,files):
    docs='documents'
    keys=list(data['packages'])
    tests=[
        lambda j:j[docs].pop(),
        lambda j:j[docs].__setitem__(2,j[docs][0]),
        lambda j:j[docs][47]['prior'].clear(),
        lambda j:j[docs][47]['spans'].pop(),
        lambda j:j[docs][47]['spans'].append(j[docs][47]['spans'][0]),
        lambda j:j[docs][9].update(blob=j[docs][10]['blob']),
        lambda j:j[docs][98].update(falsifier=''),
        lambda j:j[docs][65].update(outcome='Passed fresh replay'),
        lambda j:j[docs][174].update(decision=''),
        lambda j:j[docs][193].update(claim=''),
        lambda j:j[docs][218].update(scope=''),
        lambda j:j[docs][19]['contexts'].append(keys[0]),
        lambda j:j[docs][218]['facets'].pop(),
        lambda j:j[docs][218]['facets'][0].update(limit=''),
        lambda j:j['retained']['row'][6].pop(),
        lambda j:j['packages'][keys[0]].pop(),
        lambda j:j['references'][0].__setitem__(2,'wrong'),
        lambda j:j['external'].pop(),
        lambda j:j['outside_join'].pop()]
    def reject(fn):
        try:
            fn()
        except AssertionError:
            return
        raise RuntimeError('undetected mutation')
    for edit in tests:
        copy=deepcopy(data)
        edit(copy)
        reject(lambda:check(copy,rows,files))
    fixtures=[
        ('RT-10/ASYNC-TERMINAL-SETTLEMENT-01/evidence.json',lambda j:j['schedules'].pop()),
        ('RT-10/ATOMIC-STORE-BUFFERING-01/native-counts.json',lambda j:j[0]['counts'].__setitem__(0,42)),
        ('RT-25/TCMALLOC-CHURN-01/observations.json',lambda j:j['samples'].pop()),
        ('RT-26/EXECUTOR-ADMISSION-CREDIT-01/native-37.json',lambda j:j['native']['cases']['open-after-ack']['rows'].pop()),
        ('RT-26/TCP-TRANSPORT-ACCOUNTING-01/observations.json',lambda j:j['cases'][0]['phases'][0].update(alias_queue=-1)),
        ('RT-37/DMA-SAME-ELF-CALIBRATION-01/evidence.json',lambda j:j['profiles']['f1']['checkpoints'][1].update(disposition='success')),
        ('RT-38/PC99-PASSIVE-QUANTUM-01/raw-observation.json',lambda j:j['runs'].pop()),
        ('RT-38/PC99-PAT-INITIALIZATION-01/evidence.json',lambda j:j['upstream-default']['formula'].update(raw_linked_or='0')),
        ('RT-38/COMPOSED-WAKEUP-AND-REUSE-01/evidence.json',lambda j:j['cpu_and_device'].update(admissible=13)),
        ('RT-38/X64-M0-FULL-REFINEMENT-WAVE-01/split-01/terminal-receipt.json',
            lambda j:j['sessions']['CBaseRefine'].update(heap_exists=True)),
        ('RT-38/X64-M0-FULL-REFINEMENT-WAVE-01/design-witness/verified.json',lambda j:j.update(oracle_count='0')),
        ('RT-38/X64-PROOF-ADMISSION-CENSUS-01/evidence.json',lambda j:j['summary'].update(proof_sessions_executed=1))]
    for key,edit in fixtures:
        p=ROOT+key
        j=json.loads(files[p])
        edit(j)
        reject(lambda:controls.verify({**files,p:json.dumps(j).encode()}))
    print('Rejected',len(tests)+len(fixtures),'mutations')


if __name__=='__main__':
    assert sys.argv[1:] in ([],['--original'])
    git_id={r.split(b'\t')[1].decode():r.split()[2].decode() for r in git('ls-tree','-rz',BASE).split(b'\0')[:-1]}
    raw=(HERE/'ledger.json').read_bytes()
    assert sha(raw)=='2856a2dc2688b5d4e625d9cfd423c5c94496e6db1d197862496cbe30a736b095'
    j=json.loads(raw)
    rows,files=rosters(j)
    check(j,rows,files)
    assert controls.verify(files)==j['results']
    history.verify(files,batch,len(sys.argv)>1)
    mutation_tests(j,rows,files)
    print('230 groups cover 15431 remaining lines and retain 68 prior partial and 15 prior full-report records')
