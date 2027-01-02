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
ROOT='research/runtime-and-systems/'
D='research/research-management/RT-00/'
BASE='6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRE='ae726de8ed5cb63e5949df1518b53cf51abb6982'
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
    assert git('rev-parse',BASE+':'+ROOT[:-1]).strip()==b'beb8040651bdafb8ad5eb2f39870a3289b595998'
    return list(map(json.loads,git('show',key).splitlines()))


def fields(j,route=()):
    if isinstance(j,dict):
        for k,v in j.items():
            yield from fields(v,route+(k,))
    elif isinstance(j,list):
        for i,v in enumerate(j):
            yield from fields(v,route+(i,))
    elif (isinstance(j,str) and re.fullmatch('[a-f0-9]{64}',j) and len(route)>=2
          and isinstance(route[-1],str) and re.search(r'\.(py|rs|c|cpp|js|lean|json|jsonl|gz|toml|md|cjs|txt|h|sh|proto|s|ld|thy|S|ll|cpp|csv|log|bin|elf|gz|tla)$',route[-1])):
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
            section,pack=p[len(ROOT):].split('/')[:2]
            sibling=ROOT+section+'/'
            candidates.update(q for q in (ROOT+name,sibling+name) if q in files)
            if pack=='CONCURRENT-MOVABLE-MAPPING-01' and route[0]=='pins':
                candidates={sibling+'EXECUTOR-ADMISSION-CREDIT-01/'+name}
            if pack=='ACCOUNTING-OVERHEAD-01':
                candidates.add(sibling+pack+'/'+name)
            if pack in ('MANAGED-MOVABLE-QUOTA-CANCEL-01','MANAGED-QUOTA-CPU-BRACKETS-01') and name in ('read_quota.rs','mediated_read.rs','native_local_tasks.rs'):
                target='draft/src/server/'+name
            if pack.startswith('cortex-m3-'):
                if name=='closure-run.py' or (pack=='cortex-m3-timer' and name=='run.py'):
                    candidates={sibling+'cortex-m3-closure/run.py'}
                elif name in ('timer-run.py','stack-run.py'):
                    candidates={sibling+'cortex-m3-'+name.split('-')[0]+'/run.py'}
                elif not candidates and name in ('startup.s','step.ll','step.rs','inputs.json','memory.ld'):
                    candidates.add(sibling+'cortex-m3-closure/'+name)
                elif pack in ('cortex-m3-stack','cortex-m3-isr-effects'):
                    if name=='timer.s':
                        candidates.add(sibling+'cortex-m3-timer/timer.s')
                    if name=='stack_model.py':
                        candidates.add(sibling+'cortex-m3-stack/stack_model.py')
            if pack.startswith('riscv-') and name.startswith(('scheduler-','ipc-','base-')):
                alias,filename=name.split('-',1)
                origin='ipc' if alias=='ipc' else 'cooperative-scheduler' if alias=='scheduler' or pack=='riscv-ipc' else 'trap-isolation'
                candidates.add(sibling+'riscv-'+origin+'/'+filename)
            if pack=="cortex-m3-isr-effects" and name=="rt04_model.py":
                target="research/PROTOTYPES/RT-04-01/rt04_model.py"
            if pack=="ALLOCATOR-HOST-LINK-REPLAY-01" and route[-2] in ("sources","sources_sha256"):
                candidates.add(sibling+("ALLOCATOR-CONCURRENT-01" if p.endswith("concurrent.json") else "STATIC-ALLOCATOR-SELECTION-01")+"/"+name)
            if not candidates and pack=="X64-M0-FULL-REFINEMENT-WAVE-01" and route[-2]=="raw_sha256":
                candidates.add(sibling+pack+"/"+name)
            candidates.intersection_update(files)
            if not candidates and target in names:
                external.append([p,route,h,target,names[target]])
                continue
            if len(candidates)!=1:
                counts.append([p,route,h])
                continue
            q,=candidates
            refs.append([p,route,h,q,sha(files[q])])
    objects=batch([r[4] for r in external])
    for row in external:
        row.append(sha(objects[row[4]][1]))
    print('named external',len(external),'mismatches',sum(r[2]!=r[-1] for r in external))
    return refs,counts,external


def build():
    index=inventory()
    rows=[r for r in index if r[1].startswith(ROOT)]
    raw=batch([BASE+':'+r[1] for r in rows])
    files={}
    packages=defaultdict(list)
    for _,p,oid,size,status,*_ in rows:
        o,b=raw[BASE+':'+p]
        assert oid==o and len(b)==size
        files[p]=b
        if status=='artifact-pending':
            k='/'.join(p[len(ROOT):].split('/')[:2])
            packages[k if not k.startswith("pthread-publication/") else "pthread-publication"].append([p,o,size,sha(b)])
    context=defaultdict(list)
    for line in (HERE/'contexts.txt').read_text().splitlines():
        k,*ids=line.split()
        assert k in packages and ids
        for i in ids:
            context[int(i)].append(k)
    known={r[1]:r[2] for r in index if r[4]!='metadata'}
    docs=[]
    reviews=(HERE/'review.psv').read_text().splitlines()
    for i,(r,line) in enumerate(zip((r for r in rows if r[8]),reviews,strict=True),1):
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
    before=json.loads(git('show',PRE+':'+D+'TOOLCHAIN-RESIDUAL-01/ledger.json'))['outside']
    assert before.pop('runtime-and-systems')==dict(pending=205,partial=25,lines=15431,**{'artifact-pending':1154})
    refs,other,external=references(files,known)
    print('groups',len(docs),'prior',sum(len(d['prior']) for d in docs),'links',sum(len(d['links']) for d in docs),
          'spans',sum(len(d['spans']) for d in docs),'packages',len(packages),'digest joins',len(refs),
          'deltas',sum(x[2]!=x[4] for x in refs),'outside join',len(other))
    prior,=[r for r in rows if r[4]=="new"]
    return dict(retained=dict(row=prior,contexts=context[0]),base=BASE,previous=PRE,documents=docs,packages=packages,references=refs,
                external=external,outside_join=other,results=controls.verify(files),outside=before)


if __name__=='__main__':
    out=HERE/'ledger.json'
    payload=json.dumps(build(),indent=2,ensure_ascii=False)+'\n'
    if sys.argv[1:]==['--write']:
        out.write_text(payload)
    else:
        assert not sys.argv[1:] and out.read_text()==payload
