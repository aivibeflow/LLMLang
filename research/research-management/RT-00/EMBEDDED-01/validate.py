"""Independent exhibit invariants and targeted failures. Run alongside check.py."""
from collections import Counter
from copy import deepcopy
import json
import native
import publication
import ranking
from provenance import HERE, read, raw, sha, digest

if not __debug__:
    raise RuntimeError('assertions required')


def routes(rows):
    slots = set()
    counts = Counter()
    for p,h,route,label,n,keys,signature in rows:
        assert sha(raw(p))==h
        obj = read(p)
        for key in route:
            obj = obj[key]
        names = list(obj) if keys is None else keys
        assert n==len(set(names))==len(names)
        assert digest(sorted([name,obj[name]] for name in names))==signature
        for name in names:
            address = p,tuple(route),name
            assert address not in slots
            slots.add(address)
            counts[label.split()[0]] += 1
    assert len(slots)==7709 and len(rows)==462
    assert counts==dict(adapted=1,alias=3,binary=1,copresent=99,dafny=8,frontend=4,
                        historical=3,local=5,lowered=4,reconstructed=7,template=3,
                        **{'runtime-input':112,'digest-map':7067,'release-or-header':392})


def links(j):
    named = {'0/corpus-claim-evidence/c3','0/corpus-claim-evidence/c4',
             '3/compiler-invalidation/c1','3/compiler-invalidation/c2',
             '3/native-build-workloads/c1','3/incremental-build-comparison/c1',
             '4/snapshot-mapping-recovery/c2','6/provider-selection-races/c2',
             '7/scoped-function-retrieval/c1'}
    assert set(j['decisions'])==named
    for entry,(h,text,key,path) in j['decisions'].items():
        stage,study,criterion = entry.split('/')
        reg = f'research/research-management/registry/stage-{stage}.json'
        assert sha(raw(reg))==h
        s, = [s for s in read(reg)['studies'] if s['id']==study]
        c, = [c for c in s['criteria'] if c['id']==criterion]
        assert text==c['test']
        assert bool(key)==bool(path)==(stage in ('4','7') or stage=='3' and criterion=='c1')
        if path:
            assert key in c['evidence'] and s['reports'][key]==path and path in j['documents']
    for p,h in j['sources'].items():
        assert sha(raw(p))==h


def sweep(rows):
    keyed = {(q,s,c):(good,u) for q,s,c,good,u in rows}
    assert len(rows)==len(keyed)==180
    target = json.loads(raw(ranking.REPORT).split(b'```json')[-1].split(b'```')[0])
    for c,steps in target.items():
        group = [(s,g,u) for (_,s,k),(g,u) in keyed.items() if k==c]
        assert Counter(s for s,g,u in group)==dict(core=12,extended=12,review=12)
        for k in range(1,49):
            hit = pairs = false = correct = 0
            for s,g,u in group:
                assert len(g)==1+(s=='extended') and len(u)==(s=='review')
                count = sum(i<=k for i in g)
                hit += count>0
                pairs += count
                unresolved = bool(u and u[0]<=k)
                false += count==1 and not unresolved and s!='core'
                correct += unresolved if s=='review' else count==len(g)
            assert [hit,pairs,false,correct]==max(x for x in steps if x[0]<=k)[1:]


def reject(fn,*args):
    try:
        fn(*args)
    except (AssertionError,KeyError):
        return
    raise AssertionError('accepted mutation '+fn.__name__)


def main():
    rows = list(map(json.loads,(HERE/'routes.jsonl').read_text().splitlines()))
    j = json.loads((HERE/'evidence.json').read_text())
    routes(rows)
    links(j)
    sweep(j['ranking']['positions'])
    assert Counter(len(r[-1]) for r in j['paired_maps'])=={3:20,5:12,17:5}
    reject(routes,rows[:-1])
    reject(routes,rows[:-1]+rows[:1])
    changed = deepcopy(rows)
    changed[0][2][-1]='wrong_map'
    reject(routes,changed)
    changed = deepcopy(rows)
    changed[0][-1]='0'*64
    reject(routes,changed)
    wrong = deepcopy(j)
    wrong['decisions']['4/snapshot-mapping-recovery/c2'][-1]=native.REPORT
    reject(links,wrong)
    for i,values in [(3,[5]),(3,[4,8]),(4,[])]:
        altered = deepcopy(j['ranking']['positions'])
        record, = [r for r in altered if r[0]=='next counting value' and
                   r[1:3]==(['extended','hybrid'] if i==3 else ['review','lexical'])]
        record[i] = values
        reject(sweep,altered)
    experiment = deepcopy(read(ranking.RUN+'evidence.json'))
    experiment['observations'][0]['channels']['lexical']['shortlist'].reverse()
    reject(ranking.audit,experiment)
    pair = deepcopy(read(native.RUN+'evidence.json')['pairs'][1])
    native.outputs(pair)
    f,h = pair['results']['fresh'],pair['results']['history']
    for key in ('artifact_sha256','snapshot','table_digests'):
        altered = deepcopy(pair)
        altered['results']['history'][key]=f[key]
        reject(native.outputs,altered)
    for r in (f,h):
        r['observations'][0][0]+=1
    reject(native.outputs,pair)
    data = deepcopy(read(publication.ROOT+'raw.json'))
    arms = data['pairs']['json']['arms']
    arms['after_pending']['target']=arms['after_export']['target']
    reject(publication.audit,data)
    data = deepcopy(read(publication.ROOT+'raw.json'))
    data['pairs']['sqlite']['arms']['after_export']['stale_ref_exit']=0
    reject(publication.audit,data)
    print('Verified routes, links and cutoff sweep. Rejected 15 mutations.')


if __name__=='__main__':
    main()
