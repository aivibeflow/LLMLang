"""Check independent tree and interval populations before testing corruptions."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from subprocess import check_output
import json,sys

import controls
from check import batch

BASE='6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRE='441d230aa7d950ff66edc2ff6afb9f3a7f80febd'
ROOT='research/semantic-representation/'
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
    assert actual=={p:(r[2],r[3]) for p,r in direction.items()} and len(actual)==513
    outside=Counter()
    for group,p,_,_,status,_,_,_,ranges in index:
        name=group.split('/')[0]
        if name in ('formal-verification','language-design','research-management','toolchain-and-collaboration','runtime-and-systems','semantic-representation'):
            continue
        if ranges or status=='artifact-pending':
            outside[name,status]+=1
            outside[name,'lines']+=sum(b-a+1 for a,b in ranges or [])
    assert outside==Counter({(k,f):v for k,c in j['outside'].items() for f,v in c.items()})
    assert sum(map(Counter,j['outside'].values()),Counter())==dict(pending=238,partial=11,lines=19624,**{'artifact-pending':1239})
    objects=batch([oid for oid,_ in actual.values()]+[r[4] for r in j['external']])
    files={p:objects[oid][1] for p,(oid,_) in actual.items()}
    for p,route,h,k,o,x in j['external']:
        assert sha(objects[o][1])==x and k.endswith(route[-1])
        assert git_id[k]==o
    return direction,files


def check(j,direction,files):
    docs=j['documents']
    assert len(docs)==152 and {d['path'] for d in docs}=={p for p,r in direction.items() if r[8]}
    seen=set()
    contexts={k:[] for k in j['packages']}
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
            contexts[k].append(str(n))
        for line,target,oid,anchor in d['links']:
            assert line in spans and git_id[target]==oid
    assert scopes==dict(lines=13336,prior=41,facets=17)
    assert seen==set(j['packages']) and len(seen)==105
    assert {line.split()[0]:line.split()[1:] for line in (HERE/'contexts.txt').read_text().splitlines()}==contexts
    paths=[]
    for k,entries in j['packages'].items():
        for p,oid,size,h in entries:
            assert p==ROOT+k or p.startswith(ROOT+k+'/')
            assert (oid,size,h)==(direction[p][2],len(files[p]),sha(files[p]))
            paths.append(p)
    assert len(paths)==361 and set(paths)=={p for p,r in direction.items() if r[4]=='artifact-pending'}
    assert len(j['references'])==125 and len(j['external'])==79
    for row in j['references']+j['external']:
        p,route,h,k,*rest=row
        value=json.loads(files[p])
        for field in route:
            value=value[field]
        assert value==h
        if len(rest)==1:
            assert sha(files[k])==rest[0]
    assert [(r[3],r[2]) for r in j['references']+j['external'] if r[2]!=r[-1]]==[(ROOT+'RT-06/SEMANTIC-DEPENDENCY-INDEX.md','cb7b5a0cf8e245be636e42f0b35749c847c7aa44567adf4f23fb227bf2befb4c')]
    labels=set()
    assert len(j['outside_join'])==11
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
    assert len(labels)==215


def mutation_tests(data,rows,files):
    docs='documents'
    keys=list(data['packages'])
    tests=[
        lambda j:j[docs].pop(),
        lambda j:j[docs].__setitem__(2,j[docs][0]),
        lambda j:j[docs][134]['prior'].clear(),
        lambda j:j[docs][134]['spans'].pop(),
        lambda j:j[docs][134]['spans'].append(j[docs][134]['spans'][0]),
        lambda j:j[docs][9].update(blob=j[docs][10]['blob']),
        lambda j:j[docs][98].update(falsifier=''),
        lambda j:j[docs][65].update(outcome='Passed fresh replay'),
        lambda j:j[docs][14].update(decision=''),
        lambda j:j[docs][13].update(claim=''),
        lambda j:j[docs][21].update(scope=''),
        lambda j:j[docs][12]['contexts'].append(keys[0]),
        lambda j:j[docs][21]['facets'].pop(),
        lambda j:j[docs][21]['facets'][0].update(limit=''),
        lambda j:j[docs][19]['contexts'].clear(),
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
    controls.mutations(files,reject)
    print('Rejected',len(tests),'ledger mutations and seven fixture corruptions')


if __name__=='__main__':
    assert not sys.argv[1:]
    git_id={r.split(b'\t')[1].decode():r.split()[2].decode() for r in git('ls-tree','-rz',BASE).split(b'\0')[:-1]}
    raw=(HERE/'ledger.json').read_bytes()
    assert sha(raw)=='5e8c095d24e15e5f9cfcb40d725a5cdfc765ecdc66cca6091dc054dbe5238bee'
    j=json.loads(raw)
    rows,files=rosters(j)
    check(j,rows,files)
    contexts=deepcopy(j["documents"])
    for d in contexts:
        d.pop("prototype_context",None)
    controls.source_context(contexts,lambda keys:{k:(git_id[k],git("show",BASE+":"+k)) for k in keys})
    assert contexts==j["documents"]
    assert controls.verify(files)==j['results']

    mutation_tests(j,rows,files)
    print('152 groups, 13336 remaining lines, 41 prior records')
