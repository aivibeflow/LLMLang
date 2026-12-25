"""Reconstruct claim spans and receipt joins from pinned Git objects. Run at repository root."""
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

HERE = Path(__file__).resolve().parent
ROOT = 'research/language-design/'
MGMT = 'research/research-management/RT-00/'
BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRE = '75cc869d51399f7acbc7d1617bdd1b8507f52b86'
INVENTORY = MGMT+'CLAIM-INVENTORY-01/inventory.jsonl'
OP = MGMT+'VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT-01/claims.json'
CHECKED = controls.CHECKED
if not __debug__:
    raise RuntimeError('assertions required')
KINDS = {
    'live':'Recorded producer or editor attempts only. No live rerun.',
    'replay':'Historical comparison. No current execution.',
    'sealed':'Public boundary only. No access to restricted evidence.',
    'route':'Archived tool or native observations. No current execution inferred.',
    'finite':'Archived finite experiment. No extrapolation beyond declared inputs.',
    'proof':'Reported formal reasoning and related controls. No kernel rebuild.',
    'model':'Archived model, simulation or adapter observations. No production transfer.',
    'cost':'Historical timing and memory only. No new clocks.',
    'review':'Earlier synthesis or replay. No new reproduction by citation.',
    'design':'Proposed interpretation or architecture. No adoption inferred.',
    'plan':'Prospective scope. No result credited.',
    'index':'Navigation only. No experimental credit.'}


def git(*args):
    return subprocess.check_output(['git',*args])


def sha(b):
    return sha256(b).hexdigest()


def blobs(keys):
    stream = BytesIO(subprocess.check_output(['git','cat-file','--batch'],
                     input=''.join(k+'\n' for k in keys).encode()))
    out = {}
    for k in keys:
        oid, kind, n = stream.readline().decode().split()
        assert kind=='blob'
        out[k]=(oid,stream.read(int(n)))
        assert stream.read(1)==b'\n'
    assert not stream.read()
    return out


def source():
    assert git('rev-parse',BASE+':'+ROOT[:-1]).strip()==b'd23d5b657d19fe1dabb0a691d8d85596c8f6158d'
    assert git('rev-parse',PRE+':'+INVENTORY).strip()==b'a53afb2e2e0629bc80295b0a49909bf758990ca4'
    rows = [r for r in map(json.loads,git('show',PRE+':'+INVENTORY).splitlines())
            if r[1].startswith(ROOT) and (r[8] or r[4]=='artifact-pending')]
    content = blobs([BASE+':'+r[1] for r in rows])
    files = {}
    for _,path,oid,n,*_ in rows:
        key = path.removeprefix(ROOT)
        actual,b = content[BASE+':'+path]
        assert path.startswith(ROOT) and oid==actual and len(b)==n and key not in files
        files[key]=b
    assert len(files)==2046
    return rows,files


def outside():
    summary = defaultdict(lambda:Counter())
    for r in map(json.loads,git('show',PRE+':'+INVENTORY).splitlines()):
        if r[1].startswith((ROOT,'research/formal-verification/')):
            continue
        if r[8] or r[4]=='artifact-pending':
            counter=summary[r[0].split('/')[0]]
            counter[r[4]]+=1
            if r[8]:
                counter['lines']+=sum(b-a+1 for a,b in r[8])
    return summary


def bundle(p):
    parts = p.split('/')
    return '/'.join(parts[:2])


def packages(rows,files):
    contexts = (HERE/'contexts.psv').read_bytes()
    assert sha(contexts)=='df643921161f6e921a4444acd0e5485c88c0871f0918d1dc41118ee39d615a0a'
    packages = {}
    for line in contexts.decode().splitlines():
        key,lead,others = line.split('|')
        assert key not in packages
        packages[key]=dict(lead=int(lead),related=[int(n) for n in others.split(',') if n],files=[])
    seen = {}
    for _,path,oid,n,status,*_ in rows:
        if status!='artifact-pending':
            continue
        key=path.removeprefix(ROOT)
        data=files[key]
        if key.endswith('.gz'):
            gzip.decompress(data)
        if key.endswith('.json'):
            if key.startswith('RT-31/RT31-LOCAL-EDIT-01/') and key.endswith(('heldout.json','development.json')):
                for row in data.splitlines():
                    json.loads(row)
            else:
                json.loads(data)
        fingerprint=sha(data)
        packages[bundle(key)]['files'].append([key,oid,n,fingerprint,seen.get(fingerprint)])
        seen.setdefault(fingerprint,key)
    assert len(packages)==269 and all(r['files'] for r in packages.values())
    print('unique supporting bytes',len(seen))
    return packages


def docs(rows,files,packages):
    assignments=(HERE/'review.psv').read_bytes()
    assert sha(assignments)=='b88884a439e0617eb3cf3585d1a03ed458a324fc7db5eff9dce49ae07f27fc10'
    roster=[r for r in rows if r[8]]
    assert len(roster)==len(assignments.splitlines())==369
    prior=json.loads(git('show',BASE+':'+OP))
    receipts={r['id']:r for r in prior['claims'] if prior['reports'][r['document']]['path'].startswith(ROOT)}
    related=defaultdict(list)
    for context,package in packages.items():
        for number in [package['lead']]+package['related']:
            assert 1<=number<=369
            related[number].append(context)
    refs=set()
    known=set(git('ls-tree','-r','--name-only',BASE,'--','research/PROTOTYPES').decode().splitlines())
    result=[]
    seen=set()
    for i,(r,entry) in enumerate(zip(roster,assignments.decode().splitlines()),1):
        _,path,oid,_,_,n,excluded,_,gaps=r
        body=files[path.removeprefix(ROOT)]
        text=body.decode()
        lines=text.splitlines()
        assert n==len(lines)
        old=[]
        for folder,rid,a,b in excluded:
            claim=receipts.pop(rid)
            assert folder=='VALUES-CLEANUP-ACCOUNTING-CLAIM-AUDIT-01'
            assert prior['reports'][claim['document']]==dict(path=path,blob=oid)
            assert [a,b]==[claim['start'],claim['end']]
            assert claim['anchor'] in '\n'.join(lines[a-1:b])
            old.append(rid)
            refs.add(claim['support'][0])
        pointers={posixpath.normpath(posixpath.join(posixpath.dirname(path),p))
                  for p in re.findall(r'\]\(([^)#]+)',text)} & known
        if i==285:
            pointers.add('research/PROTOTYPES/DEPENDENCY-GRAPH-01/src/binding_build_benchmark.py')
        refs.update(pointers)
        index,kind,*items,limit,fail,decision=entry.split('|')
        assert i==int(index) and all([items,limit,fail,decision])
        begin=1
        groups=[]
        for j,item in enumerate(items,1):
            if j<len(items):
                end,statement=item.split(':',1)
                end=int(end)
            else:
                end,statement=n,item
            spans=[]
            for lo,hi in gaps:
                a,b=max(lo,begin),min(hi,end)
                if a<=b:
                    spans.append([a,b,sha('\n'.join(lines[a-1:b]).encode())])
            assert spans and statement
            id_=f'{i}.{j}'
            group=dict(id=id_,claim=statement,spans=spans)
            if id_ in CHECKED:
                group['independent_scope']=CHECKED[id_]
                seen.add(id_)
            groups.append(group)
            begin=end+1
        result.append(dict(number=i,path=path,blob=oid,sha256=sha(body),prior=old,
                           contexts=related[i],prototype_links=sorted(pointers),evidence=kind,
                           outcome=KINDS[kind],limits=limit,falsifier=fail,decision=decision,groups=groups))
    assert not receipts and seen==CHECKED.keys()
    dependencies=blobs([BASE+':'+k for k in sorted(refs)])
    pins={key.split(':',1)[1]:[oid,sha(b)] for key,(oid,b) in dependencies.items()}
    for claim in prior['claims']:
        path,oid=claim['support']
        if prior['reports'][claim['document']]['path'].startswith(ROOT):
            assert pins[path][0]==oid
    return result,pins


def producers(files,pins):
    archive={}
    for line in (HERE/'history.psv').read_text().splitlines():
        key,oid,h=line.split('|')
        assert key not in archive
        archive[key]=h
        if key.endswith('.llmlang'):
            path=key.removeprefix(ROOT).replace('.llmlang','.body.json')
            raw=json.loads(files[path])['canonicalBody'].encode()
            assert sha(raw)==h and raw.endswith(b'\n')
            assert h.encode() in files[posixpath.dirname(path)+'/evidence.json']
    assert sum(k.endswith('.llmlang') for k in archive)==23

    known={ROOT+k:sha(b) for k,b in files.items()}
    known.update({k:v[1] for k,v in pins.items()})
    inventory={r[1] for r in map(json.loads,git('show',PRE+':'+INVENTORY).splitlines())
               if r[4]=='artifact-pending' and not r[1].startswith(ROOT)}
    external={'research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/cases/CF-006-bank-withdrawal.md',
              'research/formal-verification/RT-32/SOURCE-CLEANUP-KERNEL-01/evidence.json'}
    for path,b in files.items():
        if path.endswith('/evidence.json'):
            receipt=json.loads(b)
            if isinstance(receipt,dict):
                for field in ('source_sha256','sources_sha256'):
                    src=receipt.get(field)
                    if isinstance(src,dict):
                        external.update(set(src)&inventory)
    for path,(oid,b) in blobs([BASE+':'+p for p in sorted(external)]).items():
        name=path.split(':',1)[1]
        pins[name]=[oid,sha(b)]
        known[name]=sha(b)
    by_hash=defaultdict(list)
    for k,v in known.items():
        by_hash[v].append(k)
    result=[]
    for path,data in files.items():
        if not path.endswith('/evidence.json'):
            continue
        receipt=json.loads(data)
        if not isinstance(receipt,dict):
            continue
        for field in ('source_sha256','sources_sha256','runner_sha256','protocol_sha256'):
            entries=receipt.get(field,{})
            if not isinstance(entries,dict):
                entries={field:entries}
            for label,h in entries.items():
                if not isinstance(h,str) or not re.fullmatch('[a-f0-9]{64}',h):
                    continue
                name={'runner_sha256':'run.py','protocol_sha256':'protocol.json'}.get(label,label)
                local=posixpath.normpath(posixpath.join(ROOT,posixpath.dirname(path),name))
                target=next((k for k in (name,local,'research/'+name,receipt.get('source') if label=='source_sha256' else None) if isinstance(k,str) and k in known),None)
                matches=sorted(by_hash[h])
                historical=next((k for k in (name,local) if archive.get(k)==h),None)
                if historical:
                    status='archived-template' if historical.endswith('.llmlang') else 'archived-script'
                    target=historical
                elif target and known[target]==h:
                    status='path-match'
                elif target and label not in ('runner_sha256','protocol_sha256'):
                    status='different-at-pin'
                else:
                    status='bytes-only' if matches else 'unresolved'
                result.append([path,field,label,h,status,target,matches])
    print('producer references',Counter(row[4] for row in result))
    return result


def check():
    rows,files=source()
    def read(path):
        b=files[path]
        return json.loads(gzip.decompress(b) if path.endswith('.gz') else b)
    packages_=packages(rows,files)
    records,pins=docs(rows,files,packages_)
    controls.run(read,files)
    residual=outside()
    print('groups',sum(len(d['groups']) for d in records),'checks',len(CHECKED),'outside',sum(residual.values(),Counter()))
    return dict(base=BASE,input=PRE,prior=OP,documents=records,packages=packages_,links=pins,
                producers=producers(files,pins),
                outside=residual)


if __name__=='__main__':
    data=json.dumps(check(),indent=2,ensure_ascii=False)+'\n'
    target=HERE/'ledger.json'
    if sys.argv[1:]==['--write']:
        target.write_text(data)
    else:
        assert not sys.argv[1:] and target.read_text()==data
