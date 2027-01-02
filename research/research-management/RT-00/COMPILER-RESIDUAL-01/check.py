"""Build the reviewed groups exclusively against frozen Git blobs."""
from collections import Counter,defaultdict
from hashlib import sha256
from pathlib import Path
from io import BytesIO
from subprocess import check_output
import gzip,json,posixpath,re,sys
import controls

if not __debug__:
    raise RuntimeError('assertions required')
ROOT='research/'
D='research/research-management/RT-00/'
BASE='6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRE='d7d9cf95d7237864b4e089c951bd37a9b63991d4'
HERE=Path(__file__).resolve().parent
CLASSES={'I':'Navigation only','P':'Protocol or fixture input only','R':'Source analysis or proposal only',
         'M':'Conditional model only','N':'Historical tool report only','H':'Archived proof or conditional formal model only',
         'T':'Archived workload measurements only','F':'Bounded fixture or prototype only'}
def git(*args):
    return check_output(['git',*args])


def sha(b):
    return sha256(b).hexdigest()


def batch(keys):
    keys=sorted(set(keys))
    stream=BytesIO(check_output(['git','cat-file','--batch'],
                   input=''.join(k+'\n' for k in keys).encode()))
    data={}
    for k in keys:
        oid,kind,n=stream.readline().decode().split()
        assert kind=='blob'
        data[k]=(oid,stream.read(int(n)))
        assert stream.read(1)==b'\n'
    assert not stream.read()
    return data


def inventory():
    key=PRE+':'+D+'CLAIM-INVENTORY-01/inventory.jsonl'
    assert git('rev-parse',key).strip()==b'a53afb2e2e0629bc80295b0a49909bf758990ca4'
    assert git('rev-parse',BASE+':'+ROOT[:-1]).strip()==b'426c4486c9ee80b6ae3a73b73bf8c6ab5eb51958'
    return list(map(json.loads,git('show',key).splitlines()))


def fields(j,route=()):
    if isinstance(j,dict):
        for k,v in j.items():
            yield from fields(v,route+(k,))
    elif isinstance(j,list):
        for i,v in enumerate(j):
            yield from fields(v,route+(i,))
    elif (isinstance(j,str) and re.fullmatch('[a-f0-9]{64}',j) and len(route)>=2
          and isinstance(route[-1],str) and re.search(r'\.(py|rs|c|cpp|js|lean|json|jsonl|gz|toml|md|cjs|txt|h|sh|proto|s|ld|thy|S|ll|mjs|csv|log|bin|elf|gz|tla)$',route[-1])):
        yield route,j


def references(files,known):
    tree=git('ls-tree','-rz',BASE,'--','draft','PLAN.md','language-components.toml').split(b'\0')
    names={row.split(b'\t')[1].decode():row.split()[2].decode() for row in tree if b' blob ' in row}
    names.update(known)
    external=[]
    # Explicit source maps and resolvable direction paths, not generated package tables.
    counts=[]
    refs=[]
    for p,b in files.items():
        if not p.endswith('.json'):
            continue
        for route,h in fields(json.loads(b)):
            name=route[-1]
            adj=posixpath.normpath(posixpath.join(posixpath.dirname(p),name))
            candidates={x for x in (adj,name) if x in files}
            target=name
            # Resolve named repository inputs first, then exact package paths.
            parent=p.rsplit('/',1)[0]
            for _ in range(3):
                if parent+'/'+name in files:
                    candidates.add(parent+'/'+name)
                    break
                parent=parent.rsplit('/',1)[0]
            candidates.intersection_update(files)
            if not candidates and target in names:
                external.append([p,route,h,target,names[target]])
                continue
            if len(candidates)!=1:
                counts.append([p,route,h])
                continue
            q,=candidates
            refs.append([p,route,h,q,sha(files[q])])
    # Keep diagnostic sibling mismatches. A unique byte-identical suffix
    # elsewhere is a content witness, not evidence the producer executed it.
    mismatches=[r for r in refs if r[2]!=r[4]]
    refs=[r for r in refs if r[2]==r[4]]
    counts.extend(r[:3] for r in mismatches)
    wanted={route[-1].split('/')[-1] for _,route,_ in counts}
    subset={k:o for k,o in known.items() if k.split('/')[-1] in wanted}
    blobs=batch(subset.values())
    by_digest=defaultdict(list)
    for k,o in subset.items():
        by_digest[sha(blobs[o][1])].append(k)
    unmatched=[]
    alternates=[]
    for p,route,h in counts:
        hits=[k for k in by_digest[h] if k.endswith('/'+route[-1])]
        if len(hits)!=1:
            unmatched.append([p,route,h])
            continue
        k,=hits
        alternates.append([p,route,h,k,subset[k]])
    objects=batch([r[4] for r in external])
    for row in external:
        row.append(sha(objects[row[4]][1]))
    print('named external',len(external),'mismatches',sum(r[2]!=r[-1] for r in external))
    return refs,unmatched,external,alternates,mismatches


def build():
    index=inventory()
    before=json.loads(git('show',PRE+':'+D+'SEMANTIC-RESIDUAL-01/ledger.json'))['outside']
    rows=[r for r in index if r[0].split('/')[0] in before]
    pending=sorted((r for r in rows if r[8]),key=lambda r:(not r[1].startswith(ROOT+'compiler-and-translation/'),r[1]))
    prior_only=[r for r in rows if r[4]=='prior']
    for area,expected in before.items():
        selected=[r for r in rows if r[0].split('/')[0]==area and r[4]!='prior']
        totals=Counter(r[4] for r in selected)
        totals['lines']=sum(z-a+1 for r in selected for a,z in r[8] or [])
        assert totals==expected
    raw=batch([BASE+':'+r[1] for r in rows])
    files={}
    packages=defaultdict(list)
    for _,p,oid,size,status,*_ in rows:
        o,b=raw[BASE+':'+p]
        assert oid==o and len(b)==size
        files[p]=b
        if status=='artifact-pending':
            parts=p.split('/')[1:]
            depth={'PROTOTYPES':2,'references':1,'quality-audit':1}.get(parts[0],3)
            k='/'.join(parts[:depth])
            packages[k].append([p,o,size,sha(b)])
    context=defaultdict(list)
    for line in (HERE/'contexts.txt').read_text().splitlines():
        k,*ids=line.split()
        assert k in packages and ids
        for i in ids:
            context[int(i)].append(k)
    known={r[1]:r[2] for r in index if r[4]!='metadata'}
    docs=[]
    reviews=(HERE/'review.psv').read_text().splitlines()
    for i,(r,line) in enumerate(zip(pending,reviews,strict=True),1):
        _,p,oid,_,status,n,prior,_,ranges=r
        label,test,decision=line.split('|')
        number,kind,claim=label.split(' ',2)
        assert int(number)==i
        text=files[p].decode().splitlines()
        assert len(text)==n
        links=[]
        spans=[]
        for a,z in ranges:
            spans.append([a,z,sha('\n'.join(text[a-1:z]).encode())])
            for ln in range(a,z+1):
                for link in re.findall(r'\]\(([^)\s]+)\)',text[ln-1]):
                    name,_,anchor=link.partition('#')
                    dest=posixpath.normpath(posixpath.join(posixpath.dirname(p),name))
                    if dest in known:
                        links.append([ln,dest,known[dest],anchor])
        docs.append(dict(id=i,path=p,blob=oid,digest=sha(files[p]),prior=prior,spans=spans,
                         claim=claim,falsifier=test,decision=decision,scope=CLASSES[kind],
                         outcome=controls.CHECKS.get(i,'Source matched, no independent execution'),
                         contexts=context[i],links=links))
    for line in (HERE/'decisions.psv').read_text().splitlines():
        label,limit,test,decision,result=line.split('|')
        num,a,z,kind,claim=label.split(' ',4)
        doc=docs[int(num)-1]
        a,z=int(a),int(z)
        assert any(lo<=a<=z<=hi for lo,hi,_ in doc['spans'])
        text=files[doc['path']].decode().splitlines()
        doc.setdefault('facets',[]).append(dict(start=a,end=z,sha256=sha('\n'.join(text[a-1:z]).encode()),
            claim=claim,limit=limit,falsifier=test,decision=decision,scope=CLASSES[kind],outcome=result))
    supplement=[]
    for line in (HERE/'supplement.psv').read_text().splitlines():
        main,limit,outcome,falsifier,decision=line.split('|')
        name,lo,hi,kind,claim=main.split(' ',4)
        path=ROOT+name
        lo,hi=int(lo),int(hi)
        lines=files[path].decode().splitlines()
        assert 1<=lo<=hi<=len(lines)
        supplement.append(dict(path=path,blob=known[path],lines=[lo,hi],
                digest=sha('\n'.join(lines[lo-1:hi]).encode()),claim=claim,limit=limit,
                scope=CLASSES[kind],outcome=outcome,falsifier=falsifier,decision=decision))
    retained=[dict(id=i,row=r,contexts=context[i]) for i,r in enumerate(prior_only,250)]
    refs,other,external,alternates,mismatches=references(files,known)
    print('groups',len(docs),'prior',sum(len(d['prior']) for d in docs),'links',sum(len(d['links']) for d in docs),
          'spans',sum(len(d['spans']) for d in docs),'packages',len(packages),'digest joins',len(refs),
          'deltas',sum(x[2]!=x[4] for x in refs),'outside join',len(other))
    return dict(base=BASE,previous=PRE,documents=docs,supplement=supplement,retained=retained,packages=packages,references=refs,
                external=external,alternates=alternates,sibling_deltas=mismatches,outside_join=other,results=controls.verify(files),covered=before,outside={})


if __name__=='__main__':
    out=HERE/'ledger.json'
    payload=json.dumps(build(),indent=2,ensure_ascii=False)+'\n'
    if sys.argv[1:]==['--write']:
        out.write_text(payload)
    else:
        assert not sys.argv[1:] and out.read_text()==payload
