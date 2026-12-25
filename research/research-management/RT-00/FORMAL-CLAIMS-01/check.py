"""Run from repository root with an unmodified checkout of the reviewed subjects."""
from collections import Counter, defaultdict
from hashlib import sha1, sha256
from pathlib import Path
from subprocess import check_output
import csv
import json
import sys

import contracts
import costs
import trust

if not __debug__:
    raise RuntimeError('assertions required')

BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRIOR = '50e0f6b1bde7e71f488fbf3c3c7e22298fc73022'
HOME = Path(__file__).resolve().parent.relative_to(Path.cwd())
FORMAL = Path('research/formal-verification')
INVENTORY = HOME.parent/'CLAIM-INVENTORY-01/inventory.jsonl'
FAMILIES = {'RT-08','RT-34','RT-36','CONTRACT-FORMALIZATION-CORPUS'}
BUNDLES = {
    1:'CF-007-NATIVE-COMPOSITION', 2:'CF-008-NATIVE-PREFIX', 3:'COMPOSITION-QUALIFICATION',
    17:'BINARY-SEARCH-COST',18:'CALL-COST-BINDING',20:'INFERENCE-ADJUDICATION',
    21:'INFERENCE-VECTORS',22:'LOOP-CALL-CORRESPONDENCE',23:'MERGE-RECURRENCE',
    24:'NESTED-LOOP-COST',25:'PARALLEL-EXPECTED-OUTPUT',26:'READ-LOWER-AND-QUEUE',
    27:'RESOURCE-AWARE-LOWERING',28:'RESOURCE-CONTRACT-IR',30:'PREMISE-IMPACT',
    31:'TOOLCHAIN-DEADLINE-PUBLICATION',32:'TOOLCHAIN-VERDICTS'}
RELATED = {1:[3,12],2:[3,13],3:[1,2,12,13],4:list(range(5,14)),12:[1],13:[2],
           14:[15],16:[10,18,20,28],19:[16],20:[21],21:[20,26],29:[30,32]}
FIXTURE = Path('agent-test-tasks/t04_mutations.py')
HISTORY = {15:('RT-00-CLAIM-DELTA-2026-12-18.md',[34,35]),
           1:('RT-00-Q3-FOUR-CLOSURE-REVIEW.md',[11,38]),
           2:('RT-00-Q3-FOUR-CLOSURE-REVIEW.md',[11,38])}


def git(*args):
    return check_output(['git',*map(str,args)])


def pin(path, oid=None):
    data = path.read_bytes()
    if not oid:
        oid = git('rev-parse',f'{BASE}:{path}').decode().strip()
    assert sha1(b'blob '+str(len(data)).encode()+b'\0'+data).hexdigest()==oid,path
    return {'path':str(path),'blob':oid,'sha256':sha256(data).hexdigest()}


def partition():
    assert git('rev-parse',f'{PRIOR}:{INVENTORY}').strip()==b'a53afb2e2e0629bc80295b0a49909bf758990ca4'
    assert git('rev-parse',BASE+':'+str(FORMAL)).strip()==b'91ccac9a27a9c2b09f03c42dddc6965124738d48'
    corpus = {}
    for line in git('ls-tree','-r',BASE,FORMAL).decode().splitlines():
        meta,path = line.split('\t')
        corpus[path] = meta.split()[-1]
    selected, remaining = {},[]
    rows = [r for r in map(json.loads,git('show',f'{PRIOR}:{INVENTORY}').splitlines())
            if r[1].startswith(str(FORMAL)+'/')]
    assert [(r[1],r[2]) for r in rows]==list(corpus.items())
    for r in rows:
        path = Path(r[1])
        if path.parts[2] in FAMILIES:
            assert r[4] in ('pending','artifact-pending') and not r[6]
            selected[path] = pin(path,r[2])
            if path.suffix=='.md':
                assert r[8]==[[1,len(path.read_text().splitlines())]]
        else:
            remaining.append(r)
    assert len(selected)==102 and len(remaining)==2567
    return selected,remaining


def reports(selected):
    paths = sorted(p for p in selected if p.suffix=='.md')
    assert len(paths)==32
    docs = dict(enumerate(paths,1))
    roots = {i:docs[i].parent/(folder+'-01') for i,folder in BUNDLES.items()}
    covered = set(paths)
    records = {}
    for i,p in docs.items():
        support = []
        if i in roots:
            files = sorted(f for f in selected if f.parent==roots[i])
            assert files and covered.isdisjoint(files)
            covered.update(files)
            support.extend(selected[f] for f in files)
        if i==15:
            support.append(pin(FIXTURE))
            assert support[-1]['sha256']=='249f432e65c308ff659d4894fe20a74d12ef42df40c593a93a9b21f73fe77547'
            for path in (FIXTURE,p):
                assert git('show','9176a0144c43833b77511af6c1c71bdcea6d6797:'+str(path))==path.read_bytes()
        if i==29:
            for number in (19,40,59,69,82,83):
                adr, = Path('draft/adr').glob(f'{number:03d}-*.md')
                assert '**Status** — Accepted' in adr.read_text()
                support.append(pin(adr))
        if i==30:
            support.append(pin(FORMAL/'RT-32/TWO-EDGE-PREMISE-AUTHORITY-01/evidence.json'))
        record = dict(selected[p],doc=i,related=RELATED.get(i,[]),support=support,claims=[])
        if i in HISTORY:
            name,lines = HISTORY[i]
            record['prior_review'] = dict(pin(HOME.parent/name),lines=lines)
        records[i] = record
    assert covered==set(selected)
    with (HOME/'review.psv').open() as file:
        for entry in csv.DictReader(file,delimiter='|'):
            assert None not in entry and all(entry.values())
            i = int(entry.pop('doc'))
            claims = records[i]['claims']
            low = claims[-1]['lines'][1]+1 if claims else 1
            high = int(entry.pop('end'))
            lines = docs[i].read_text().splitlines()
            assert 1<=low<=high<=len(lines)
            if (i,low)==(19,22):
                assert high==53
                for number in range(22,54):
                    case,subject,target,track = [s.strip() for s in lines[number-1].strip('|').split('|')]
                    assert case==f'CXB-{number-21:03d}'
                    claims.append(dict(entry,id=case,lines=[number,number],claim=subject+' — '+target,
                                       decision='Proposed '+track+' oracle for '+case,
                                       falsifier='A case within the named model contradicts '+target))
            else:
                claims.append(dict(entry,id=f'D{i:02d}-L{low}',lines=[low,high]))
    for i,p in docs.items():
        lines = p.read_text().splitlines()
        assert records[i]['claims'][-1]['lines'][1]==len(lines)
        for c in records[i]['claims']:
            lo,hi = c['lines']
            c['slice_sha256'] = sha256('\n'.join(lines[lo-1:hi]).encode()).hexdigest()
    # The individual proposed controls share the enclosing oracle but have
    # distinct analytic discriminators. They are not observed mutant runs.
    witnesses = iter((HOME/'discriminators.txt').read_text().splitlines())
    for case,(negatives,mutants) in enumerate([(4,4)]*4+[(4,5),(8,7),(9,10),(9,11)],1):
        i = case+5
        assert next(witnesses)==f'CF-{case:03d}'
        ids = []
        for n,line in enumerate(docs[i].read_text().splitlines(),1):
            if not line.startswith(('| NC-', '| MUT-')):
                continue
            code,subject,*target = [s.strip() for s in line.strip('|').split('|')]
            ids.append(code)
            group, = [c for c in records[i]['claims'] if c['lines'][0]<=n<=c['lines'][1]]
            group.setdefault('controls',[]).append(dict(line=n,control=code,subject=subject,
                proposed=target,analytic_check=next(witnesses)))
        assert ids==[f'{tag}-{n:02d}' for tag,count in [('NC',negatives),('MUT',mutants)]
                     for n in range(1,count+1)]
    assert next(witnesses,None) is None
    return list(records.values()),docs,roots


def observations(docs,roots):
    for i in [1,2]:
        contracts.seed_checks(roots[i])
    contracts.bank(roots[1])
    contracts.pipe(roots[2])
    assert len(json.loads((roots[3]/'evidence.json').read_text())['axioms'])==12
    trust.helper(FIXTURE,docs[15])
    trust.policy(roots[30])
    trust.toolchain(FORMAL/'RT-36')
    costs.checks(FORMAL/'RT-34')


def main():
    selected,remaining = partition()
    ledger,docs,roots = reports(selected)
    observations(docs,roots)
    summary = dict(revision=BASE,prior=PRIOR,reviewed=len(docs),support=len(selected)-len(docs),
                   lines=sum(len(p.read_text().splitlines()) for p in docs.values()),
                   classes=Counter(c['class'] for r in ledger for c in r['claims']),
                   residual_files=Counter(r[4] for r in remaining),
                   residual_lines=sum(b-a+1 for r in remaining for a,b in r[8] or []),
                   retained_receipts=sum(len(r[6]) for r in remaining))
    groups = defaultdict(Counter)
    for group,_,_,_,status,_,_,_,gaps in remaining:
        groups[group][status]+=1
        groups[group]['lines']+=sum(b-a+1 for a,b in gaps or [])
    print(summary)
    assert summary['lines']+summary['residual_lines']==32164
    for file,data in [('ledger.json',ledger),('summary.json',dict(summary,groups=groups)),('residual.jsonl',remaining)]:
        target = HOME/file
        body = (''.join(json.dumps(r,separators=(',',':'))+'\n' for r in data)
                if file.endswith('jsonl') else json.dumps(data,indent=2,sort_keys=True,ensure_ascii=False)+'\n')
        if sys.argv[1:]==['--write']:
            target.write_text(body)
        assert target.read_bytes()==body.encode(),target


if __name__=='__main__':
    main()
