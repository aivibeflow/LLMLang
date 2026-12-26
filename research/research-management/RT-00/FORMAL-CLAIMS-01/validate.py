"""Independent roster, interval, control and negative checks. No producer imports."""
import copy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tempfile
import contracts

if not __debug__:
    raise RuntimeError('assertions required')

HERE = Path(__file__).resolve().parent
BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRIOR = '50e0f6b1bde7e71f488fbf3c3c7e22298fc73022'
ROOT = 'research/formal-verification/'
SOURCE = 'research/research-management/RT-00/CLAIM-INVENTORY-01/inventory.jsonl'


def git(*args):
    return subprocess.check_output(['git',*args])


def roster(ledger, residual):
    inventory = [r for r in map(json.loads,git('show',PRIOR+':'+SOURCE).splitlines()) if r[1].startswith(ROOT)]
    source = git('ls-tree','-r','--name-only',BASE,'--',ROOT).decode().splitlines()
    assert [r[1] for r in inventory]==source
    families = ('RT-34/','RT-36/','RT-08/','CONTRACT-FORMALIZATION-CORPUS/')
    target = [p for p in source if p.removeprefix(ROOT).startswith(families)]
    assert residual==[r for r in inventory if r[1] not in target]
    assert [d['path'] for d in ledger]==sorted(p for p in target if p.endswith('.md'))
    own = []
    for d in ledger:
        own.append(d['path'])
        own.extend(s['path'] for s in d['support'] if s['path'] in target)
    assert sorted(own)==sorted(target)


def spans(doc):
    data = git('cat-file','blob',BASE+':'+doc['path'])
    assert sha256(data).hexdigest()==doc['sha256']
    lines = data.decode().splitlines()
    covered = []
    controls = []
    for c in doc['claims']:
        a,b = c['lines']
        assert a<=b
        covered.extend(range(a,b+1))
        assert sha256('\n'.join(lines[a-1:b]).encode()).hexdigest()==c['slice_sha256']
        assert all(c[k].strip() for k in ('class','claim','check','limit','falsifier','decision'))
        for challenge in c.get('controls',[]):
            n = challenge['line']
            assert a<=n<=b and challenge['analytic_check']
            assert lines[n-1].startswith('| '+challenge['control']+' |')
            controls.append(n)
    assert covered==list(range(1,len(lines)+1))
    assert controls==[i for i,line in enumerate(lines,1) if line.startswith(('| NC-', '| MUT-')) and '| ... |' not in line]


def sealed(records):
    # Detect altered prose even if someone regenerates the ledger. This
    # commitment protects review identity only, not scientific truth.
    encoded = json.dumps(records,indent=2,sort_keys=True,ensure_ascii=False)+'\n'
    assert sha256(encoded.encode()).hexdigest()=='caf5b1dfd9704aeb4bd95fa5fe8de25f252624ddd02b8f902ca57b0620045462'


def reject(f,*args):
    try:
        f(*args)
    except AssertionError:
        return
    raise RuntimeError('accepted altered evidence')


def corrupt(root,checker):
    # Alter the retained observation and its digest together, leaving the
    # historical summaries intact. The independent model must still reject.
    with tempfile.TemporaryDirectory() as tmp:
        target = Path(tmp)
        name = 'raw-observations.jsonl.gz'
        data = gzip.decompress((root/name).read_bytes()).splitlines(keepends=True)
        for i,row in enumerate(map(json.loads,data)):
            if checker is contracts.bank and row['variant']=='omit_fee_refund' and len(row['actual']['trace'])==4 and not row['risk']:
                row['actual'] = row['reference']
                break
            if checker is contracts.pipe and row.get('early_success') and row['early_success']!=row['actual']:
                row['early_success'] = row['actual']
                break
        else:
            raise RuntimeError('no contrary case')
        data[i] = json.dumps(row).encode()+b'\n'
        raw = b''.join(data)
        (target/name).write_bytes(gzip.compress(raw))
        (target/'evidence.json').write_text(json.dumps({'raw_sha256':sha256(raw).hexdigest()}))
        reject(checker,target)


if __name__=='__main__':
    ledger = json.loads((HERE/'ledger.json').read_bytes())
    residual = list(map(json.loads,(HERE/'residual.jsonl').read_bytes().splitlines()))
    roster(ledger,residual)
    sealed(ledger)
    for doc in ledger:
        spans(doc)
    reject(roster,ledger[:-1],residual)
    reject(roster,ledger+ledger[:1],residual)
    reject(roster,ledger,residual[1:])
    doc = copy.deepcopy(ledger[0])
    doc['path'] = ledger[1]['path']
    reject(spans,doc)
    doc = copy.deepcopy(ledger[1])
    doc['claims'][1]['lines'][0] -= 1
    reject(spans,doc)
    doc = copy.deepcopy(ledger[5])
    next(c for c in doc['claims'] if 'controls' in c)['controls'].pop()
    reject(spans,doc)
    altered = copy.deepcopy(ledger)
    altered[0]['claims'][3]['check']='no discrepancies'
    reject(sealed,altered)
    for doc,check in zip(ledger[:2],(contracts.bank,contracts.pipe)):
        corrupt(Path(doc['support'][0]['path']).parent,check)
    print('32 reports, disjoint support and residual, full line and control coverage, nine negatives passed')
