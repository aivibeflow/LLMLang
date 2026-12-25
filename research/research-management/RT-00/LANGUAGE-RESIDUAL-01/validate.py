"""Independent population and provenance cross-check plus negative tests of controls."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from subprocess import check_output
import sys

if not __debug__:
    raise RuntimeError('assertions required')

HERE = Path(__file__).resolve().parent
BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRIOR = '75cc869d51399f7acbc7d1617bdd1b8507f52b86'
ARCHIVE = 'e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c'
ROOT = 'research/language-design/'
DIR = 'research/research-management/RT-00/'


def git(*args):
    return check_output(['git',*args])


def original(path):
    return git('show',PRIOR+':'+DIR+path)


def sha(b):
    return sha256(b).hexdigest()


def tree(pin):
    rows = git('ls-tree','-r',pin,'--',ROOT).decode().splitlines()
    return {row.split('\t')[1]:row.split()[2] for row in rows}


def population(data,rows):
    index=list(map(json.loads,original('CLAIM-INVENTORY-01/inventory.jsonl').splitlines()))
    current=tree(BASE)
    assert {r[1]:r[2] for r in index if r[1].startswith(ROOT)}==current
    assert len(current)==2134
    assert Counter(r[4] for r in index if r[1] in current)==dict(
        pending=353,partial=16,metadata=87,new=1,**{'artifact-pending':1677})
    marker,=[r for r in index if r[1] in current and r[4]=='new']
    assert len(marker[6])==13 and not marker[8] and marker[2]=='6906f89d2accef044d23a2877add52791d96c80a'
    assert rows==[r for r in index if r[1] in current and r[4] in ('pending','partial','artifact-pending')]
    outside=[r for r in index if r[1] not in current and not r[1].startswith('research/formal-verification/')
             and (r[8] or r[4]=='artifact-pending')]
    assert Counter(r[4] for r in outside)==dict(pending=1173,partial=103,**{'artifact-pending':4349})
    prev=json.loads(original('FORMAL-RESIDUAL-01/ledger.json'))['outside']
    assert prev.pop('language-design')==dict(pending=353,partial=16,lines=31166,**{'artifact-pending':1677})
    assert prev==data['outside']
    for family, expected in data['outside'].items():
        scope=[r for r in outside if r[0].split('/')[0]==family]
        counts=Counter(r[4] for r in scope)
        counts['lines']=sum(y-x+1 for r in scope for x,y in (r[8] or []))
        assert counts==expected
    assert sum(t.get('lines',0) for t in data['outside'].values())==99802
    return current


def cover(data,rows,files):
    assert data['base']==BASE and data['input']==PRIOR
    reports=data['documents']
    assert [d['path'] for d in reports]==[r[1] for r in rows if r[8]]
    old=json.loads(git('show',BASE+':'+DIR+'VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT-01/claims.json'))
    receipts={r['id']:r for r in old['claims'] if old['reports'][r['document']]['path'].startswith(ROOT)}
    authored=(HERE/'review.psv').read_text().splitlines()
    assert len(authored)==len(reports)==369
    groups=total=0
    contexts={}
    for line in (HERE/'contexts.psv').read_text().splitlines():
        package,lead,others=line.split('|')
        contexts[package]=[int(i) for i in [lead]+others.split(',') if i]
    assert len(contexts)==len(data['packages'])==269
    for i,(report,row) in enumerate(zip(reports,[r for r in rows if r[8]]),1):
        path=report['path']
        b=files[path[len(ROOT):]]
        assert report['blob']==row[2] and report['sha256']==sha(b)
        lines=b.decode().splitlines()
        assert report['number']==i and len(lines)==row[5]
        assert report['contexts']==[p for p,ids in contexts.items() if i in ids]
        n,kind,*assignments,limit,fail,decision=authored[i-1].split('|')
        assert (int(n),kind,limit,fail,decision)==(i,report['evidence'],report['limits'],
                                                 report['falsifier'],report['decision'])
        assert report['outcome'] and len(assignments)==len(report['groups'])
        excluded=set()
        assert report['prior']==[r[1] for r in row[6]]
        for ident in report['prior']:
            r=receipts.pop(ident)
            assert old['reports'][r['document']]=={'path':path,'blob':row[2]}
            assert r['anchor'] in '\n'.join(lines[r['start']-1:r['end']])
            excluded.update(range(r['start'],r['end']+1))
        covered=[]
        first=1
        for j,(claim,entry) in enumerate(zip(report['groups'],assignments),1):
            last=int(entry.split(':')[0]) if j<len(assignments) else len(lines)
            assert claim['claim']==(entry.split(':',1)[1] if j<len(assignments) else entry)
            assert claim['id']==f'{i}.{j}' and claim['spans']
            for a,b,digest in claim['spans']:
                assert first<=a<=b<=last and digest==sha('\n'.join(lines[a-1:b]).encode())
                covered.extend(range(a,b+1))
            first=last+1
            groups+=1
        assert covered==sorted(set(range(1,len(lines)+1))-excluded)
        total+=len(covered)
    assert not receipts and (total,groups)==(31166,473)
    artifacts=[]
    seen={}
    for package,record in data['packages'].items():
        assert contexts[package]==[record['lead']]+record['related']
        for path,oid,size,digest,duplicate in record['files']:
            assert path==package or path.startswith(package+'/')
            assert size==len(files[path]) and sha(files[path])==digest
            assert duplicate==seen.get(digest)
            seen.setdefault(digest,path)
            artifacts.append((ROOT+path,oid))
    assert len(seen)==1638 and sorted(artifacts)==[(r[1],r[2]) for r in rows if not r[8]]


def refuses(test,*args):
    try:
        test(*args)
    except AssertionError:
        return
    raise RuntimeError('accepted mutation')



def mutations(data,rows,files):
    for change in ('omit','duplicate','stale','swap','verdict','prior','falsifier','context','artifact'):
        z=deepcopy(data)
        docs=z['documents']
        if change=='omit':
            docs.pop()
        elif change=='duplicate':
            docs.append(docs[0])
        elif change=='stale':
            docs[1]['blob']='0'*40
        elif change=='swap':
            docs[3],docs[4]=docs[4],docs[3]
        elif change=='verdict':
            docs[0]['groups'][0]['claim']='published aggregate confirmed'
        elif change=='prior':
            docs[219]['groups'][0]['spans'][0][1]=36
        elif change=='falsifier':
            docs[5]['falsifier']=''
        elif change=='context':
            docs[2]['contexts']=[]
        else:
            next(iter(z['packages'].values()))['files'].pop()
        refuses(cover,z,rows,files)

    import controls
    def corrupt(test,path,edit):
        def altered(key):
            obj=json.loads(files[key])
            if key==path:
                edit(obj)
            return obj
        refuses(test,altered)
    corrupt(controls.formats,'RT-01/BAML-QWEN-CONTROLLED-FORMAT-03/evaluation-raw.json',
            lambda obj:obj['rows'].pop())
    corrupt(controls.requirements,'RT-02/EVIDENCE-GATES-01/evidence.json',
            lambda obj:obj['factorial_controls']['analyzer_unknown'].update(contract_admission=True))
    corrupt(controls.requirements,'RT-02/SEMANTIC-DIRECTION-01/evidence.json',
            lambda obj:obj['complete_domain_cases']['shifted_condition'].update(candidate_only=11))
    corrupt(controls.routes,'RT-03/ROUTE-RESOURCE-GATE-01/evidence.json',
            lambda obj:obj['cases'][0]['controls'][0].update(outcome='pruned'))
    corrupt(controls.contracts,'RT-04/JOINT-CONTRACTS-01/evidence.json',
            lambda obj:obj['counts'].update(jointly_feasible_pairs=923521))
    corrupt(controls.contracts,'RT-04/CANCELLATION-VISIBILITY-01/evidence.json',
            lambda obj:obj['summary']['compensate'].update(cancelled=24))
    corrupt(lambda read:controls.syntax(read,files),'RT-31/RT31-LOCAL-EDIT-01/serial/results.json',
            lambda obj:obj['verdicts'][0].update(status='value-error'))


def unpack(oids):
    stream=BytesIO(check_output(['git','cat-file','--batch'],input=''.join(k+'\n' for k in oids).encode()))
    files={}
    for key in oids:
        oid,kind,n=stream.readline().decode().split()
        assert oid==key and kind=='blob'
        files[oid]=stream.read(int(n))
        assert stream.read(1)==b'\n'
    assert not stream.read()
    return files


def history(data,files,current,full):
    from hashlib import sha1
    marker=json.loads(original('CLAIM-INVENTORY-01/claims.json'))
    previous=[r for r in marker if r['id'].startswith('P')]
    assert len(previous)==13
    for claim in previous:
        assert claim['blob']==current[ROOT+'RT-01/AGENT-MARKER-PAIR-01/REPORT.md']
        for path,oid in claim['evidence'].items():
            assert current[path]==oid
    known={ROOT+k:sha(v) for k,v in files.items()}
    for path,(oid,h) in data['links'].items():
        assert git('rev-parse',BASE+':'+path).decode().strip()==oid
        assert sha(git('cat-file','blob',oid))==h
        known[path]=h
    archive=tree(ARCHIVE) if full else {}
    old={}
    for line in (HERE/'history.psv').read_text().splitlines():
        path,oid,h=line.split('|')
        assert path not in old
        old[path]=h
        if full:
            assert archive[path]==oid and sha(git('cat-file','blob',oid))==h
        if path.endswith('.llmlang'):
            raw=json.loads(files[path[len(ROOT):].replace('.llmlang','.body.json')])['canonicalBody'].encode()
            assert sha(raw)==h and sha1(f'blob {len(raw)}\0'.encode()+raw).hexdigest()==oid
        else:
            assert known[path]!=h
    assert len(old)==36
    rows=data['producers']
    assert Counter(r[4] for r in rows)=={'path-match':374,'bytes-only':33,'archived-template':25,
                                        'archived-script':17,'unresolved':106}
    assert {r[5] for r in rows if r[4].startswith('archived-')}==old.keys()
    for path,field,name,h,status,target,matches in rows:
        field_value=json.loads(files[path])[field]
        assert h==(field_value[name] if isinstance(field_value,dict) else field_value)
        assert matches==sorted(p for p,v in known.items() if v==h)
        if status.startswith('archived-'):
            assert old[target]==h
        elif status=='path-match':
            assert target in matches
        else:
            assert bool(matches)==(status=='bytes-only')


if __name__=='__main__':
    assert sys.argv[1:] in ([],['--original'])
    ledger=(HERE/'ledger.json').read_bytes()
    assert sha(ledger)=='be08f7ac5c64f84087ae92d0ccfc96c3a486dc68d6d942fe42e6a2d721dfea2f'
    data=json.loads(ledger)
    rows=[r for r in map(json.loads,original('CLAIM-INVENTORY-01/inventory.jsonl').splitlines())
          if r[1].startswith(ROOT) and (r[8] or r[4]=='artifact-pending')]
    current=population(data,rows)
    payloads=unpack(sorted({r[2] for r in rows}))
    files={r[1][len(ROOT):]:payloads[r[2]] for r in rows}
    cover(data,rows,files)
    history(data,files,current,bool(sys.argv[1:]))
    mutations(data,rows,files)
    print('473 groups, 33 previous receipts, 1677 artifacts, 16 mutations passed')
    print('original e6e13777 tree checked' if sys.argv[1:] else 'recorded historical identities only')
