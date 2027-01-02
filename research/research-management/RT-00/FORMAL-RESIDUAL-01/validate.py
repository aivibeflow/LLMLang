"""Independent population and provenance cross-check plus negative tests of controls."""
from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from subprocess import check_output
import sys
import tarfile

if not __debug__:
    raise RuntimeError('assertions required')

HERE = Path(__file__).resolve().parent
BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRIOR = 'd8a45cdfcb139e32be2cd6412b255a83eb491436'
ARCHIVE = '3db116db5686e213c15240465a4b10269ee97a28'
ROOT = 'research/formal-verification/'
DIR = 'research/research-management/RT-00/'
POB = 'PROOF-OBLIGATION-BENCHMARK/'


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
    first=json.loads(original('FORMAL-CLAIMS-01/ledger.json'))
    second=json.loads(original('RT33-RESIDUAL-01/ledger.json'))
    taken=[d['path'] for d in first]
    taken.extend(s['path'] for d in first for s in d['support'] if s['path'] in current)
    # Prior cross-reference supports a comparison but did not retire the RT-32 study.
    taken.remove(ROOT+"RT-32/TWO-EDGE-PREMISE-AUTHORITY-01/evidence.json")
    taken.extend(ROOT+'RT-33/'+d['path'] for d in second['documents'])
    taken.extend(ROOT+'RT-33/'+p+'/'+r[0] for p,v in second['packages'].items() for r in v)
    assert len(set(taken))==len(taken)==1138
    assert [r for r in index if r[1] in current.keys()-set(taken)]==rows
    assert len(rows)==1531 and len(current)==2669
    assert len([p for p in current if p.endswith('.md')])==429
    outside=[r for r in index if r[1] not in current and (r[8] or r[4]=='artifact-pending')]
    assert Counter(r[4] for r in outside)==dict(pending=1526,partial=119,**{'artifact-pending':6026})
    for family, expected in data['outside'].items():
        scope=[r for r in outside if r[0].split('/')[0]==family]
        counts=Counter(r[4] for r in scope)
        counts['lines']=sum(y-x+1 for r in scope for x,y in (r[8] or []))
        assert counts==expected
    assert sum(t.get('lines',0) for t in data['outside'].values())==130968
    return current


def cover(data,rows,files):
    assert data['base']==BASE and data['input']==PRIOR
    reports=data['documents']
    assert [d['path'] for d in reports]==[r[1] for r in rows if r[8]]
    old=json.loads(git('show',BASE+':'+DIR+'OBSERVATIONAL-PROOF-CLAIM-AUDIT-01/claims.json'))
    receipts={r['id']:r for r in old['claims']}
    authored=(HERE/'review.psv').read_text().splitlines()
    assert len(authored)==len(reports)==224
    groups=total=0
    contexts={}
    for line in (HERE/'contexts.psv').read_text().splitlines():
        package,lead,others=line.split('|')
        contexts[package]=[int(i) for i in [lead]+others.split(',') if i]
    assert len(contexts)==len(data['packages'])==182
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
    assert not receipts and (total,groups)==(16644,445)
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
    assert len(seen)==1284 and sorted(artifacts)==[(r[1],r[2]) for r in rows if not r[8]]


def history(data,files,current,full):
    refs=data['benchmark_receipts']
    assert len(refs)==95 and len(set(r[2] for r in refs))==93
    earlier=tree(ARCHIVE) if full else {}
    for case,role,path,commit,blob,hash_ in refs:
        assert sha(files[path])==hash_
        if commit:
            assert commit==ARCHIVE and not blob
            if full:
                assert earlier[ROOT+path]==current[ROOT+path]
        else:
            assert case=='POB-034' and blob==current[ROOT+path]
    sources=json.loads(files[POB+'C3-RESIDUAL-REVIEW-01/sources.json'])
    inputs=[s for group in sources.values() for s in group.values()]
    assert len(inputs)==27
    for item in inputs:
        assert current[ROOT+POB+item['path']]==item['blob']
        assert sha(files[POB+item['path']])==item['sha256']
    for path,(oid,h) in data['links'].items():
        assert git('rev-parse',BASE+':'+path).decode().strip()==oid
        assert sha(git('cat-file','blob',oid))==h


def table(files):
    p,=[p for p in files if p.startswith('CONTRACT-CNL-FULL-FORM-MUTATIONS') and p.endswith('.md')]
    lines=files[p].decode().splitlines()
    cells=[[int(s.replace(',','').replace('*','')) for s in l.split('|')[2:-1]] for l in lines[71:81]]
    assert cells[-1]==[7992,200,7792,4974,154]
    assert list(map(sum,zip(*cells[:-1])))==[7992,200,7792,5054,154]
    assert '2,818' in lines[84]
    assert 7792-5054==2738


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
            docs[0]['groups'][1]['claim']='published aggregate confirmed'
        elif change=='prior':
            docs[100]['groups'][0]['spans'][0][1]=7
        elif change=='falsifier':
            docs[5]['falsifier']=''
        elif change=='context':
            docs[2]['contexts']=[]
        else:
            next(iter(z['packages'].values()))['files'].pop()
        refuses(cover,z,rows,files)
    import controls
    def read(p):
        return json.loads(gzip.decompress(files[p]) if p.endswith('.gz') else files[p])
    for key,mutate in [('1-drop',lambda x:x['calls'][-1][-1]['report']['report'].update(status='VERIFIED')),
                       ('2-skip',lambda x:x.update(profile='2')),
                       ('1',lambda x:x['boogie'].append('unrelated')),
                       ('20',lambda x:x['calls'][-1][-1]['report']['report'].update(primitive_boundaries=[]))]:
        raw=read(controls.FULL+'raw/'+key+'.json')
        p,=[r for r in read(controls.FULL+'summary.json')['profiles'] if r[0]==key]
        mutate(raw)
        refuses(controls.profile,raw,p)
    def corrupt(test,path,edit):
        def edited(p):
            obj=read(p)
            if p==path:
                edit(obj)
            return obj
        refuses(test,edited)
    corrupt(controls.finite,'CONTRACT-CNL-FULL-FORM-MUTATIONS-01/evidence.json',
            lambda x:x['records'].pop())
    corrupt(controls.finite,'CONTRACT-CNL-FULL-FORM-MUTATIONS-01/evidence.json',
            lambda x:x['records'][0].update(first_observation=0))
    corrupt(controls.logos,'RT-07/LOGOS-NATIVE-AXIOM-ORIGINS-01/origins.json.gz',
            lambda x:x['declarations'].popitem())
    corrupt(controls.recovery,'RT-07/SOLVER-SESSION-RECOVERY-01/evidence.json',
            lambda x:x['solvers']['z3']['cases'][6].update(blind_tail='sat'))
    corrupt(controls.issuers,'RT-32/STORED-CALLEE-ISSUER-01/evidence.json',
            lambda x:x['offline_case_results']['revoked_first_only'].update(disposition='closed'))
    corrupt(controls.issuers,'RT-32/PORTABLE-PROVIDER-CLOSURE-01/replay-91.json',
            lambda x:x['versions']['2'].update(publication='published'))
    key=POB+'smt-transition-state-results/stdout.txt'
    refuses(controls.transitions,{**files,key:files[key].replace(b'unsat',b'sat',1)})


if __name__=='__main__':
    assert sys.argv[1:] in ([],['--original'])
    ledger=(HERE/'ledger.json').read_bytes()
    assert sha(ledger)=='3505d6d57e05ab2ebcb833ea223b33eaff16ffad67663d70e170498e7da5ff71'
    data=json.loads(ledger)
    rows=list(map(json.loads,original('RT33-RESIDUAL-01/residual.jsonl').splitlines()))
    current=population(data,rows)
    included={r[1] for r in rows}
    with tarfile.open(fileobj=BytesIO(git('archive',BASE,ROOT))) as git_archive:
        files={f.name[len(ROOT):]:git_archive.extractfile(f).read()
               for f in git_archive if f.name in included}
    cover(data,rows,files)
    table(files)
    history(data,files,current,bool(sys.argv[1:]))
    mutations(data,rows,files)
    print('445 groups, 66 previous receipts, 1307 artifacts, 20 mutations passed')
    print('original 3db116db tree checked' if sys.argv[1:] else 'content checks only for 3db116db')
