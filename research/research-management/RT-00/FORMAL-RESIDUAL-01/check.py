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
ROOT = 'research/formal-verification/'
MGMT = 'research/research-management/RT-00/'
BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRE = 'd8a45cdfcb139e32be2cd6412b255a83eb491436'
INPUT = MGMT+'RT33-RESIDUAL-01/residual.jsonl'
INVENTORY = MGMT+'CLAIM-INVENTORY-01/inventory.jsonl'
OP = MGMT+'OBSERVATIONAL-PROOF-CLAIM-AUDIT-01/claims.json'
PROTOTYPE = 'research/PROTOTYPES/DEPENDENCY-GRAPH-01/'
EXTRA = {90:'src/formal_core.py',91:'src/symbolic_relational.py',92:'src/proof_boundary.py',
         93:'tests/test_logos_runner.py',94:'logos_binding/SourceCpcRefutation.lean',
         95:'src/qf_lia_profile.py',96:'src/qf_lia_ir.py',97:'logos_binding/SourceQueryEnvelope.lean',
         98:'logos_binding/SourceCommandSemantics.lean',157:'logos_binding/ObservableRewrite.lean',
         211:'spg_lean/SpgObservations.lean'}
CHECKED = {
    '1.2':'CONTRADICTED. Trial recount and table sum give 5054 differences and 2738 equal.',
    '4.1':'Replayed finite runner, joined 40 seeds, 56 obligations, 108 results',
    '4.2':'53 archive profiles matched to request, function, report, status and dispatch',
    '4.3':'Five strict refusals and separate finite scope and index counts',
    '6.1':'Reconstructed admission counts for shared strict controls',
    '8.2':'Recounted 34 exact, 14 conditional and eight projections including supplement',
    '9.2':'Rejoined all eight edits to original obligations and recounted the 56',
    '11.1':'Finite roster only, 108 results and 80 cells',
    '13.1':'Coverage matrix denominators and finite producer replay',
    '16.2':'Three archived outcomes per case, no independent admission rerun',
    '18.2':'Lean rows joined to TLC and SMT, no kernel execution',
    '19.2':'26 dropped-tail differences across 40 logical lists',
    '20.2':'39 skip and 24 last differences over 120 logical questions',
    '21.2':'24 duplicate losses and 30 order failures',
    '30.2':'102 attempted shifts, 39 guarded, 21 equal-byte wrong addresses',
    '43.2':'Counted both balanced diagonal patterns and 24 full permutations',
    '55.2':'64 signed overflow pairs, excluding ordinary publication',
    '63.2':'Same slot population as 30.2',
    '64.2':'Same slot population as 30.2',
    '66.1':'Same six admitted input arithmetic comparison as 4.3',
    '75.2':'798 archived solver labels plus two opposite projection controls',
    '80.2':'712 equal and 86 different across three aligned records, no TLC state rerun',
    '143.1':'Compiled API hashes and 2121 transitive names matched to rebuild receipt',
    '143.2':'194 native origin counts, 601 in largest',
    '152.1':'Four historical theorem roster hashes match 2118 native plus three standard names',
    '167.1':'Fault and repair transcript recount for each engine',
    '167.2':'Exit zero and trailing SAT versus fresh UNSAT retained',
    '179.1':'Rehashed advertised schemas and catalog response in three stores',
    '202.2':'Two seed records for local, terminal and publication statuses',
    '213.2':'Seven current run records and distinct prior checker digest in each seed',
    '214.2':'Offline issuer decisions recalculated for 11 cases, no maintained admission'}
KINDS = {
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
    assert git('rev-parse',PRE+':'+INPUT).strip()==b'ea2a5bdbefb578397cd0d1aea9b04307190b268f'
    assert git('rev-parse',PRE+':'+INVENTORY).strip()==b'a53afb2e2e0629bc80295b0a49909bf758990ca4'
    rows = list(map(json.loads,git('show',PRE+':'+INPUT).splitlines()))
    content = blobs([BASE+':'+r[1] for r in rows])
    files = {}
    for _,path,oid,n,*_ in rows:
        key = path.removeprefix(ROOT)
        actual,b = content[BASE+':'+path]
        assert path.startswith(ROOT) and oid==actual and len(b)==n and key not in files
        files[key]=b
    assert len(files)==1531
    return rows,files


def outside():
    summary = defaultdict(lambda:Counter())
    for r in map(json.loads,git('show',PRE+':'+INVENTORY).splitlines()):
        if r[1].startswith(ROOT):
            continue
        if r[8] or r[4]=='artifact-pending':
            counter=summary[r[0].split('/')[0]]
            counter[r[4]]+=1
            if r[8]:
                counter['lines']+=sum(b-a+1 for a,b in r[8])
    return summary


def bundle(p):
    parts = p.split('/')
    return '/'.join(parts[:2]) if parts[0] in ('RT-07','RT-32',controls.POB[:-1]) else parts[0]


def packages(rows,files):
    contexts = (HERE/'contexts.psv').read_bytes()
    assert sha(contexts)=='63f27391687451a1a48fc0caa560c294e6a54f31d4a950e7479d375b66f9b752'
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
            json.loads(data)
        fingerprint=sha(data)
        packages[bundle(key)]['files'].append([key,oid,n,fingerprint,seen.get(fingerprint)])
        seen.setdefault(fingerprint,key)
    assert len(packages)==182 and all(r['files'] for r in packages.values())
    print('unique supporting bytes',len(seen))
    return packages


def docs(rows,files,packages):
    assignments=(HERE/'review.psv').read_bytes()
    assert sha(assignments)=='f40326c10c5d3e65eb2a43ec7cb6a0dcfc2e0f84bdcef8cd8f8003b9b35531af'
    roster=[r for r in rows if r[8]]
    assert len(roster)==len(assignments.splitlines())==224
    prior=json.loads(git('show',BASE+':'+OP))
    receipts={r['id']:r for r in prior['claims']}
    related=defaultdict(list)
    for context,package in packages.items():
        for number in [package['lead']]+package['related']:
            assert 1<=number<=224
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
            assert folder=='OBSERVATIONAL-PROOF-CLAIM-AUDIT-01'
            assert prior['reports'][claim['document']]==dict(path=path,blob=oid)
            assert [a,b]==[claim['start'],claim['end']]
            assert claim['anchor'] in '\n'.join(lines[a-1:b])
            old.append(rid)
            refs.add(claim['support'][0])
        pointers={posixpath.normpath(posixpath.join(posixpath.dirname(path),p))
                  for p in re.findall(r'\]\(([^)#]+)',text)} & known
        if i in EXTRA:
            pointers.add(PROTOTYPE+EXTRA[i])
        if i==193:
            pointers.update(PROTOTYPE+'tests/test_'+t+'.py' for t in (
                'impact_planning','dependency_discovery','semantic_dependency_index'))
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
        assert pins[path][0]==oid
    return result,pins


def check():
    rows,files=source()
    def read(path):
        b=files[path]
        return json.loads(gzip.decompress(b) if path.endswith('.gz') else b)
    packages_=packages(rows,files)
    records,pins=docs(rows,files,packages_)
    receipts,final=controls.obligations(read,files)
    controls.dispatch(read,files)
    controls.transitions(files)
    for test in (controls.finite,controls.logos,controls.recovery,controls.issuers):
        test(read)
    controls.smoke(files)
    residual=outside()
    print('groups',sum(len(d['groups']) for d in records),'checks',len(CHECKED),'outside',sum(residual.values(),Counter()))
    return dict(base=BASE,input=PRE,prior=OP,documents=records,packages=packages_,links=pins,
                benchmark_receipts=receipts,benchmark_after_review=final,outside=residual)


if __name__=='__main__':
    data=json.dumps(check(),indent=2,ensure_ascii=False)+'\n'
    target=HERE/'ledger.json'
    if sys.argv[1:]==['--write']:
        target.write_text(data)
    else:
        assert not sys.argv[1:] and target.read_text()==data
