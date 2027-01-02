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
PRE='d7d9cf95d7237864b4e089c951bd37a9b63991d4'
ROOT='research/'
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
    areas=json.loads(git('show',PRE+':'+D+'SEMANTIC-RESIDUAL-01/ledger.json'))['outside']
    assert j['covered']==areas and j['outside']=={}
    direction={r[1]:r for r in index if r[0].split('/')[0] in areas}
    assert len(direction)==1523
    census=Counter()
    for name,r in direction.items():
        assert git_id[name]==r[2]
        if r[4]!='prior':
            census[r[4]]+=1
            census['lines']+=sum(z-a+1 for a,z in r[8] or [])
    assert census==dict(pending=238,partial=11,lines=19624,**{'artifact-pending':1239})
    objects=batch([r[2] for r in direction.values()]+[r[4] for r in j['external']+j['alternates']])
    files={k:objects[r[2]][1] for k,r in direction.items()}
    for p,route,h,k,o in j['alternates']:
        assert git_id[k]==o and k.endswith('/'+route[-1]) and sha(objects[o][1])==h
    for p,route,h,k,o,x in j['external']:
        assert h==sha(objects[o][1])==x and k.endswith(route[-1]) and git_id[k]==o
    return direction,files


def check(j,direction,files):
    assert j["outside"]=={}
    docs=j['documents']
    assert len(docs)==249 and {d['path'] for d in docs}=={p for p,r in direction.items() if r[8]}
    assert len(j['supplement'])==15
    for row in j['supplement']:
        p=row['path']
        assert row['blob']==direction[p][2] and all(row.values())
        a,z=row['lines']
        assert sha('\n'.join(files[p].decode().splitlines()[a-1:z]).encode())==row['digest']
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
            assert k in j['packages']
            seen.add(k)
            contexts[k].append(str(n))
        for line,target,oid,anchor in d['links']:
            assert line in spans and git_id[target]==oid
    assert scopes==dict(lines=19624,prior=55,facets=27)
    assert [r['row'] for r in j['retained']]==[r for r in direction.values() if r[4]=='prior']
    for i,r in enumerate(j['retained'],250):
        assert i==r['id']
        for k in r['contexts']:
            seen.add(k)
            contexts[k].append(str(i))
    assert seen==set(j['packages']) and len(seen)==204
    assert {line.split()[0]:sorted(line.split()[1:]) for line in (HERE/'contexts.txt').read_text().splitlines()}=={k:sorted(v) for k,v in contexts.items()}
    paths=[]
    for k,entries in j['packages'].items():
        for p,oid,size,h in entries:
            assert p==ROOT+k or p.startswith(ROOT+k+'/')
            assert (oid,size,h)==(direction[p][2],len(files[p]),sha(files[p]))
            paths.append(p)
    assert len(paths)==1239 and set(paths)=={p for p,r in direction.items() if r[4]=='artifact-pending'}
    assert [len(j[k]) for k in ('references','external','alternates','outside_join','sibling_deltas')]==[455,22,144,410,27]
    for p,route,h,k,x in j['references']:
        assert sha(files[k])==x==h
    for p,route,h,k,x in j['sibling_deltas']:
        assert sha(files[k])==x!=h
        assert any(r[:3]==[p,route,h] and r[3]!=k for r in j['alternates'])
    labels=set()
    cache={}
    for row in j['references']+j['external']+j['alternates']+j['outside_join']:
        p,route,h=row[:3]
        if p not in cache:
            cache[p]=json.loads(files[p])
        current=cache[p]
        for field in route:
            current=current[field]
        assert current==h and (p,tuple(route)) not in labels
        labels.add((p,tuple(route)))
    assert len(labels)==1031
    for line,d in zip((HERE/'review.psv').read_text().splitlines(),docs,strict=True):
        main,falsifier,decision=line.split('|')
        assert [main.split(' ',2)[2],falsifier,decision]==[d['claim'],d['falsifier'],d['decision']]


def mutation_tests(data,rows,files):
    docs='documents'
    keys=list(data['packages'])
    tests=[
        lambda j:j[docs].pop(),
        lambda j:j[docs].__setitem__(2,j[docs][0]),
        lambda j:j[docs][133]['prior'].clear(),
        lambda j:j[docs][133]['spans'].pop(),
        lambda j:j[docs][133]['spans'].append(j[docs][133]['spans'][0]),
        lambda j:j[docs][9].update(blob=j[docs][10]['blob']),
        lambda j:j[docs][98].update(falsifier=''),
        lambda j:j[docs][65].update(outcome='Passed fresh replay'),
        lambda j:j[docs][14].update(decision=''),
        lambda j:j[docs][13].update(claim=''),
        lambda j:j[docs][7].update(scope=''),
        lambda j:j[docs][12]['contexts'].append(keys[0]),
        lambda j:j[docs][7]['facets'].pop(),
        lambda j:j[docs][7]['facets'][0].update(limit=''),
        lambda j:j[docs][14]['contexts'].clear(),
        lambda j:j['packages'][keys[0]].pop(),
        lambda j:j['references'][0].__setitem__(2,'wrong'),
        lambda j:j['external'].pop(),
        lambda j:j['outside_join'].pop(),
        lambda j:j['supplement'].pop(),
        lambda j:j['supplement'][2].update(limit=''),
        lambda j:j['alternates'].pop(),
        lambda j:j['retained'].pop(),
        lambda j:j['sibling_deltas'].pop(),
        lambda j:j['outside'].update(fake=1),
        lambda j:j[docs][1].update(claim='All targets proven')]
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
        ('SSA-PARALLEL-COPIES','evidence.json',lambda j:j['moves'].pop()),
        ('MULTIVERSION-GUARDS','evidence.json',lambda j:j['counts'].update(multiple_eligible=0)),
        ('INHERITED-DESCRIPTOR-ALIAS','raw-37.json',lambda j:j['rows'][0]['events'][3].update(value=0)),
        ('LLVM-ROUNDING-VERSIONS','evidence.json',lambda j:j['profiles']['19/O3']['counts']['strict'].update(value_mismatches=0)),
        ('MATCHED-BACKEND-MODES','replay.json',lambda j:j['samples'].pop()),
        ('PRODUCTION-READ-OCCURRENCE-SLICES','evidence-37.json',lambda j:j['modes']['link_only'].update(build_status='verified')),
        ('PROOF-REVOCATION','evidence.json',lambda j:j['matrix']['retroactive-checker'].update(cached_incorrect_acceptance=0)),
        ('TEMPLATE-LIFECYCLE','evidence.json',lambda j:j['matrix'].update(proposed=315))]
    for study,name,edit in fixtures:
        p,=[p for p in files if p.endswith('/'+study+'-01/'+name)]
        j=json.loads(files[p])
        edit(j)
        reject(lambda:controls.verify({**files,p:json.dumps(j).encode()}))
    print('Rejected',len(tests),'ledger mutations and',len(fixtures),'fixture corruptions')


if __name__=='__main__':
    assert not sys.argv[1:]
    git_id={r.split(b'\t')[1].decode():r.split()[2].decode() for r in git('ls-tree','-rz',BASE).split(b'\0')[:-1]}
    raw=(HERE/'ledger.json').read_bytes()
    assert sha(raw)=='a13f71be54a4b20d18af1a37fffb2aa5681f0764431f301f7accd4e4d12c3398'
    j=json.loads(raw)
    rows,files=rosters(j)
    check(j,rows,files)
    assert controls.verify(files)==j['results']
    mutation_tests(j,rows,files)
    import population
    from check import inventory
    population.verify(inventory(),j)
