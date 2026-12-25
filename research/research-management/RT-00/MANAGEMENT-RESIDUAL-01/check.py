"""Rebuild against Git objects only. Working registry is deliberately excluded."""
from collections import Counter, defaultdict
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import gzip
import json
import posixpath
import re
import subprocess
import sys

import controls

if not __debug__:
    raise RuntimeError("enable assertions")
BASE='6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRE='328a2904fb94765d4421114acb762c25c17fdc6e'
ROOT='research/research-management/'
D=ROOT+'RT-00/'
HERE=Path(__file__).resolve().parent
CLASS={
    'review':'Historical synthesis or source inspection only',
    'replay':'Reported replay, no current tool execution',
    'route':'Archived native or tool observation only',
    'model':'Archived model or conditional estimate only',
    'cost':'Historical measurements only',
    'finite':'Bounded comparison reported on declared inputs only',
    'proof':'Recorded formal evidence, kernel not repeated',
    'index':'Navigation without experimental credit',
    'design':'Recommendation or guidance without inferred adoption',
    'plan':'Prospective protocol, no result credited'}


def git(*args):
    return subprocess.check_output(['git',*args])


def sha(b):
    return sha256(b).hexdigest()


def batch(keys):
    keys=sorted(set(keys))
    stream=BytesIO(subprocess.check_output(['git','cat-file','--batch'],
                   input=''.join(k+'\n' for k in keys).encode()))
    data={}
    for k in keys:
        oid,kind,n=stream.readline().decode().split()
        assert kind=='blob'
        data[k]=(oid,stream.read(int(n)))
        assert stream.read(1)==b'\n'
    assert not stream.read()
    return data


def scope():
    assert git('rev-parse',BASE+':'+ROOT[:-1]).strip()==b'f1408b8d798faad5652f3ac8e35b76c4bcdec21d'
    inventory=D+'CLAIM-INVENTORY-01/inventory.jsonl'
    assert git('rev-parse',PRE+':'+inventory).strip()==b'a53afb2e2e0629bc80295b0a49909bf758990ca4'
    index=list(map(json.loads,git('show',PRE+':'+inventory).splitlines()))
    before=json.loads(git('show',PRE+':'+D+'LANGUAGE-RESIDUAL-01/ledger.json'))
    assert sum(x[4]=='unresolved' for x in before['producers'])==104
    outside=before['outside']
    assert outside.pop('research-management')=={'pending':304,'lines':26076,'artifact-pending':667}
    rows=[r for r in index if r[1].startswith(ROOT)]
    assert len(rows)==971 and not any(r[6] for r in rows)
    assert all(r[4] in ('pending','artifact-pending') for r in rows)
    payload=batch([BASE+':'+r[1] for r in rows])
    files={}
    for _,path,oid,n,*_ in rows:
        actual,b=payload[BASE+':'+path]
        assert actual==oid and n==len(b)
        files[path[len(ROOT):]]=b
    return rows,files,index,outside


def build():
    rows,files,index,outside=scope()
    packages={}
    context=defaultdict(list)
    for line in (HERE/'contexts.psv').read_text().splitlines():
        key,lead,others=line.split('|')
        ids=[int(x) for x in [lead]+others.split(',') if x]
        assert len(ids)==len(set(ids)) and key not in packages
        packages[key]=dict(lead=ids[0],related=ids[1:],files=[])
        for i in ids:
            assert 1<=i<=304
            context[i].append(key)
    for _,path,oid,size,status,*_ in rows:
        if status=='pending':
            continue
        rel=path[len(ROOT):]
        k,=[k for k in packages if rel==k or rel.startswith(k+'/')]
        data=files[rel]
        packages[k]['files'].append([rel,oid,size,sha(data)])
        if rel.endswith('.gz'):
            data=gzip.decompress(data)
        if rel.removesuffix('.gz').endswith('.json'):
            json.loads(data)
    assert len(packages)==216 and all(p['files'] for p in packages.values())
    def read(i,name='evidence.json'):
        package,=[k for k in context[i] if packages[k]['lead']==i and k+'/'+name in files]
        data=files[package+'/'+name]
        return json.loads(gzip.decompress(data) if name.endswith('.gz') else data)
    extra=controls.run(read,files,batch,BASE,index)
    known={r[1]:r[2] for r in index if r[4]!='metadata'}
    docs=[]
    review=(HERE/'review.psv').read_text().splitlines()
    for i,(row,line) in enumerate(zip([r for r in rows if r[8]],review,strict=True),1):
        _,path,oid,_,_,n,*_=row
        b=files[path[len(ROOT):]]
        text=b.decode()
        lines=text.splitlines()
        assert len(lines)==n and row[-1]==[[1,n]]
        num,kind,record=line.split(' ',2)
        *items,limit,falsifier,decision=record.split('|')
        assert i==int(num) and all([limit,falsifier,decision,items])
        groups=[]
        start=1
        for j,entry in enumerate(items,1):
            if j==len(items):
                end,claim=n,entry
            else:
                last,claim=entry.split(':',1)
                end=int(last)
            assert start<=end<=n and claim
            group_id=f'{i}.{j}'
            g=dict(id=group_id,claim=claim,lines=[start,end],
                   sha256=sha('\n'.join(lines[start-1:end]).encode()))
            if group_id in controls.CHECKED:
                g['independent_scope']=controls.CHECKED[group_id]
            groups.append(g)
            start=end+1
        # Only literal links to known public research objects. Preserve the
        # source line and fragment. Neither implies historical applicability.
        pointers=[]
        for pos,l in enumerate(lines,1):
            for target in re.findall(r'\]\(([^)\s]+)\)',l):
                name,_,frag=target.partition('#')
                key=posixpath.normpath(posixpath.join(posixpath.dirname(path),name))
                if key in known:
                    pointers.append([pos,key,known[key],frag])
        docs.append(dict(number=i,path=path,blob=oid,sha256=sha(b),contexts=context[i],
                         links=pointers,evidence=kind,outcome=CLASS[kind],limits=limit,
                         falsifier=falsifier,decision=decision,groups=groups))
    assert controls.CHECKED.keys()=={g['id'] for r in docs for g in r['groups'] if 'independent_scope' in g}
    print('documents',len(docs),'groups',sum(len(r['groups']) for r in docs),
          'links',sum(len(r['links']) for r in docs),'checks',len(controls.CHECKED))
    print('outside',sum((Counter(v) for v in outside.values()),Counter()))
    return dict(base=BASE,previous=PRE,documents=docs,packages=packages,receipts=extra,outside=outside)


if __name__=='__main__':
    result=json.dumps(build(),ensure_ascii=False,indent=2)+'\n'
    output=HERE/'ledger.json'
    if sys.argv[1:]==['--write']:
        output.write_text(result)
    else:
        assert not sys.argv[1:] and result==output.read_text()
