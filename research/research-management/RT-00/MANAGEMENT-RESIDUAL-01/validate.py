"""Independent reconstruction of population, line cover and negative tests."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
from subprocess import check_output
import gzip
import json
import sys

import controls
import history

if not __debug__:
    raise RuntimeError("enable assertions")

HERE=Path(__file__).resolve().parent
ROOT='research/research-management/'
PRE='328a2904fb94765d4421114acb762c25c17fdc6e'
BASE='6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'


def digest(b):
    return sha256(b).hexdigest()


def previous(name):
    return check_output(['git','show',PRE+':'+ROOT+'RT-00/'+name])


def population(data,inventory):
    assert (data['base'],data['previous'])==(BASE,PRE)
    actual=history.tree(BASE,ROOT)
    selected={r[1]:(r[2],r[3]) for r in inventory if r[1].startswith(ROOT)}
    assert actual==selected and len(actual)==971
    outside=Counter()
    for r in inventory:
        direction=r[0].split('/')[0]
        if direction in ('language-design','formal-verification','research-management'):
            continue
        if r[8] or r[4]=='artifact-pending':
            outside[direction,r[4]]+=1
            outside[direction,'lines']+=sum(h-l+1 for l,h in r[8] or [])
    assert outside==Counter({(k,x):n for k,v in data['outside'].items() for x,n in v.items()})
    assert sum((Counter(v) for v in data['outside'].values()),Counter())=={
        'pending':869,'partial':103,'lines':73726,'artifact-pending':3682}
    return actual


def cover(data,actual,files,known):
    docs=data['documents']
    assert [d['path'] for d in docs]==sorted(p for p in actual if p.endswith('.md'))
    assert len(docs)==304
    assignments={}
    for line in (HERE/'contexts.psv').read_text().splitlines():
        key,i,related=line.split('|')
        assignments[key]=[int(s) for s in [i]+related.split(',') if s]
    assert len(assignments)==216 and assignments.keys()==data['packages'].keys()
    seen=[]
    for k,record in data['packages'].items():
        assert assignments[k]==[record['lead']]+record['related']
        assert record['files']
        for path,oid,size,h in record['files']:
            assert path==k or path.startswith(k+'/')
            assert actual[ROOT+path]==(oid,size) and digest(files[path])==h
            seen.append(ROOT+path)
    assert len(seen)==667 and sorted(seen)==sorted(p for p in actual if not p.endswith('.md'))
    total=groups=links=0
    for i,(r,assignment) in enumerate(zip(docs,(HERE/'review.psv').read_text().splitlines(),strict=True),1):
        p=r['path']
        b=files[p[len(ROOT):]]
        assert (r['blob'],len(b))==actual[p] and r['sha256']==digest(b)
        assert r['contexts']==[k for k,ids in assignments.items() if i in ids]
        lines=b.decode().splitlines()
        n,kind,rest=assignment.split(' ',2)
        *claims,limit,falsifier,decision=rest.split('|')
        assert int(n)==i==r['number'] and kind==r['evidence'] and r['outcome']
        assert (limit,falsifier,decision)==(r['limits'],r['falsifier'],r['decision'])
        begin=1
        for j,(g,c) in enumerate(zip(r['groups'],claims,strict=True),1):
            a,z=g['lines']
            assert a==begin and a<=z<=len(lines) and g['id']==f'{i}.{j}'
            assert c==(str(z)+':' if j<len(claims) else '')+g['claim']
            assert g.get('independent_scope')==controls.CHECKED.get(g['id'])
            assert g['sha256']==digest('\n'.join(lines[a-1:z]).encode())
            begin=z+1
            groups+=1
        assert begin==len(lines)+1
        total+=len(lines)
        for line,path,oid,fragment in r['links']:
            assert known[path]==oid and '](' in lines[line-1] and fragment in lines[line-1]
            links+=1
    assert (groups,total,links)==(371,26076,3875)


def refuse(test,*args):
    try:
        test(*args)
    except AssertionError:
        return
    raise RuntimeError('mutation escaped')


def mutations(data,actual,files,known,read):
    for edit in (
        lambda d,p:d.pop(),
        lambda d,p:d.append(d[0]),
        lambda d,p:d.reverse(),
        lambda d,p:d[4].update(blob='0'*40),
        lambda d,p:d[0].update(falsifier=''),
        lambda d,p:d[1]['groups'][0].update(lines=[1,31]),
        lambda d,p:d[2]['groups'][1].update(lines=[30,335]),
        lambda d,p:d[1]['groups'][0].update(claim='adopted'),
        lambda d,p:d[2].update(evidence='proof'),
        lambda d,p:d[38].update(contexts=[]),
        lambda d,p:next(iter(p.values()))['files'].pop(),
        lambda d,p:p['registry'].update(lead=1)):
        z=deepcopy(data)
        edit(z['documents'],z['packages'])
        refuse(cover,z,actual,files,known)
    def corrupt(test,i,edit,filename='evidence.json'):
        def altered(n,name='evidence.json'):
            j=read(n,name)
            if n==i and name==filename:
                edit(j)
            return j
        refuse(test,altered)
    corrupt(controls.attribution,39,lambda j:next(iter(j['link_attribution']['observations'].values())).update(run_id=44941928320))
    corrupt(controls.attribution,119,lambda j:j['current_gaps'].pop(),'citations.json.gz')
    corrupt(controls.producers,208,lambda j:j['fields'][0].update(label='stale'))
    corrupt(controls.relations,152,lambda j:j.update(open_ordinals=[]))
    corrupt(controls.screen,184,lambda j:j['reports'][0].update(warnings=['wrong']),'structure.json')
    corrupt(controls.checked_read,276,lambda j:j[0].update(outcome='conflicting'),'cells.json.gz')
    corrupt(controls.synthesis,286,lambda j:j['joins'][0].update(origin='unearned'))
    corrupt(controls.synthesis,301,lambda j:j['matrix'][0].update(keep_composed_admission='proved'))
    corrupt(controls.synthesis,303,lambda j:
            j['classes'][0]['without_support'].update(exact_outcome_and_discharge=['missing']),'evidence.json.gz')


def main():
    assert sys.argv[1:] in ([],['--original'])
    raw=(HERE/'ledger.json').read_bytes()
    assert digest(raw)=='1670fc71c6e2b330fa0b2900eae0be61fd74863107ccb9cb85a2e0f58abaa914'
    data=json.loads(raw)
    inventory=list(map(json.loads,previous('CLAIM-INVENTORY-01/inventory.jsonl').splitlines()))
    actual=population(data,inventory)
    known={r[1]:r[2] for r in inventory if r[4]!='metadata'}
    # Fetch immutable blob IDs independently of the generator's revision:path routing.
    from check import batch
    payload=batch([oid for oid,_ in actual.values()])
    files={p[len(ROOT):]:payload[oid][1] for p,(oid,_) in actual.items()}
    cover(data,actual,files,known)
    def read(i,name='evidence.json'):
        keys=data['documents'][i-1]['contexts']
        path,=[k+'/'+name for k in keys if data['packages'][k]['lead']==i and k+'/'+name in files]
        b=files[path]
        return json.loads(gzip.decompress(b) if path.endswith('.gz') else b)
    records=controls.producers(read)
    assert records==data['receipts']['historical_producers']
    if sys.argv[1:]:
        history.verify(read,batch,records,inventory)
    mutations(data,actual,files,known,read)
    print('304 reports, 371 groups, 667 supporting objects and 21 mutations passed')


if __name__=='__main__':
    main()
