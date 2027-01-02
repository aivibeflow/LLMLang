"""Check independent tree and interval populations before testing corruptions."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from subprocess import check_output
import gzip,json,sys

import controls
from check import batch

BASE='6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRE='8af40ae040c26d5566803ed5ca7a9b1e7d8ddeaf'
ROOT='research/toolchain-and-collaboration/'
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
    assert actual=={p:(r[2],r[3]) for p,r in direction.items()} and len(actual)==1269
    outside=Counter()
    for group,p,_,_,status,_,_,_,ranges in index:
        name=group.split('/')[0]
        if name in ('formal-verification','language-design','research-management','toolchain-and-collaboration'):
            continue
        if ranges or status=='artifact-pending':
            outside[name,status]+=1
            outside[name,'lines']+=sum(b-a+1 for a,b in ranges or [])
    assert outside==Counter({(k,f):v for k,c in j['outside'].items() for f,v in c.items()})
    assert sum(map(Counter,j['outside'].values()),Counter())==dict(pending=578,partial=53,lines=48391,**{'artifact-pending':2754})
    objects=batch([oid for oid,_ in actual.values()]+[r[4] for r in j['external']])
    files={p:objects[oid][1] for p,(oid,_) in actual.items()}
    for p,route,h,k,o,x in j['external']:
        assert sha(objects[o][1])==x and k.endswith(route[-1])
        assert git_id[k]==o
    return direction,files


def check(j,direction,files):
    docs=j['documents']
    assert len(docs)==341 and {d['path'] for d in docs}=={p for p,r in direction.items() if r[8]}
    seen=set()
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
    assert scopes==dict(lines=25335,prior=97,facets=32)
    assert seen==set(j['packages']) and len(seen)==251
    paths=[]
    for k,entries in j['packages'].items():
        for p,oid,size,h in entries:
            assert p==ROOT+k or p.startswith(ROOT+k+'/')
            assert (oid,size,h)==(direction[p][2],len(files[p]),sha(files[p]))
            paths.append(p)
    assert len(paths)==928 and set(paths)=={p for p,r in direction.items() if r[4]=='artifact-pending'}
    assert len(j['references'])==370 and len(j['external'])==548
    for row in j['references']+j['external']:
        p,route,h,k,*rest=row
        value=json.loads(files[p])
        for field in route:
            value=value[field]
        assert value==h
        if len(rest)==1:
            assert sha(files[k])==rest[0]
    assert sum(r[2]!=r[-1] for r in j['references']+j['external'])==10


def history(j,files,full):
    def read(path):
        return json.loads(files[ROOT+path])
    observations=read('RT-11/CURRENT-BUILD-ROUTE-BOUNDARY-01/source-observations.json')
    assert len(observations)==3
    paths=observations['main']['blobs']
    assert len(paths)==5
    for record in observations.values():
        assert record['blobs']==paths
        for path,oid in paths.items():
            assert git_id[path]==oid
            assert git('rev-parse',PRE+':'+path).decode().strip()==oid
            if full:
                assert git('rev-parse','dee9cf9e6024dabe69e74587fa616e13ca99aa63:'+path).decode().strip()==oid
                assert git('rev-parse',record['commit']+':'+path).decode().strip()==oid
    for path,line,term in [('c_abi.rs',721,b'C import requires a regular static archive'),('lib.rs',449,b'"build_package" => self.build'),('lib.rs',2651,b'native::compile('),
                           ('native.rs',4613,b'Command::new(&rustc)'),('native.rs',4696,b'run_build_tool(compiler')]:
        assert term in git('show',BASE+':draft/src/server/'+path).splitlines()[line-1]
    if not full:
        return
    j9=json.loads(gzip.decompress(files[ROOT+'RT-11/ORDINARY-COMPILED-ACTION-BOUNDARY-01/raw.json.gz']))
    for p,oid in j9['source_objects'].items():
        assert git('rev-parse',j9['baseline']+':'+p).decode().strip()==oid
    comparisons=[]
    for row in j['references']+j['external']:
        p,route,h,k,*rest=row
        if h!=rest[-1] or 'DARWIN-RECOVERY-REPLAY-01/' in p or 'NATIVE-MERGE-DRIVER-REPLAY-01/' in p:
            receipt=json.loads(files[p])
            # Same-receipt commits establish coexistence, not an inferred producer run.
            coexist={'sqlite-git-crash-recovery':'5c502e33b1ea44d9963b68493cbcee6c86cc2204',
                     'canonical-git-layouts':'e7d5181f72601f6c5e446beeb3b397bc90241fbc'}
            pin=coexist.get(p.split('/')[-2]) or receipt.get('baseline') or receipt['pin']
            if pin in coexist.values():
                assert git('show',pin+':'+p)==files[p]
            comparisons.append((pin+':'+k,h))
    blobs=batch([k for k,h in comparisons])
    for k,h in comparisons:
        assert sha(blobs[k][1])==h
    print('Historical producer comparisons',len(comparisons),'unique paths at revision',len(blobs))


def mutation_tests(data,rows,files):
    docs='documents'
    keys=list(data['packages'])
    tests=[
        lambda j:j[docs][8]['facets'].pop(),
        lambda j:j[docs][8]['facets'][0].update(limit=''),
        lambda j:j[docs].pop(),
        lambda j:j[docs].__setitem__(2,j[docs][0]),
        lambda j:j[docs][132]['prior'].clear(),
        lambda j:j[docs][132]['spans'].pop(),
        lambda j:j[docs][132]['spans'].append(j[docs][132]['spans'][0]),
        lambda j:j[docs][8].update(blob=j[docs][9]['blob']),
        lambda j:j[docs][99].update(falsifier=''),
        lambda j:j[docs][111].update(outcome='Passed fresh replay'),
        lambda j:j[docs][174].update(decision=''),
        lambda j:j[docs][193].update(claim=''),
        lambda j:j[docs][318].update(scope=''),
        lambda j:j[docs][19]['contexts'].append(keys[-1]),
        lambda j:j['packages'][keys[0]].pop(),
        lambda j:j['references'][0].__setitem__(2,'wrong'),
        lambda j:j['external'].pop()]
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
        ('RT-11/ORDINARY-COMPILED-ACTION-BOUNDARY-01/summary.json',lambda j:j.update(compiler_invocations=11)),
        ('RT-14/RT14-NATIVE-EXACT-LOOKUP-03/evaluation-raw.json',lambda j:j['rounds'].pop()),
        ('RT-17/WIRE-POSITIONS-01/evidence.json',lambda j:j['sessions'][0].update(outcome='wrong')),
        ('RT-19/PERSISTENT-STORE-BENCHMARK-01/raw.json',lambda j:j['cases'][2]['timing_ns'].update(initial_start=0)),
        ('RT-20/EXACT-SELECTION-EVIDENCE-01/evidence.json',lambda j:j['cohorts']['37']['bind']['verdicts'].update(full=True)),
        ('RT-23/GIT-PREPARED-CRASH-01/evidence.json',lambda j:j['cases']['files/kill'].update(ordinary_retry='published')),
        ('RT-24/INDEPENDENT-MERGE-01/evidence.json',lambda j:j['counts'].update(merged_capacity_violation=0)),
        ('RT-27/METADATA-FIRST-01/evidence.json',lambda j:j['runs']['scan']['128'].update(decodes=128))]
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
    assert sha(raw)=='f75331a8ec976bcee3ed1ab09015444a8697744fc2835cda5f634622d41f16a1'
    j=json.loads(raw)
    rows,files=rosters(j)
    check(j,rows,files)
    assert controls.verify(files)==j['results']
    history(j,files,len(sys.argv)>1)
    mutation_tests(j,rows,files)
    print('341 groups cover 25335 remaining lines and retain 97 prior records')
