"""Read retained native observations without importing their producer or expected fields."""
from collections import Counter
from hashlib import sha256
from itertools import product
import gzip
import json


def rows(root):
    data = gzip.decompress((root/'raw-observations.jsonl.gz').read_bytes())
    evidence = json.loads((root/'evidence.json').read_text())
    assert sha256(data).hexdigest() == evidence['raw_sha256']
    return list(map(json.loads, data.splitlines()))


def transfer(s, n, risk, variant):
    a,b,r,c = s
    cost = min(50,(n+(0 if variant == 'fee_floor' else 99))//100)
    total = n + cost
    ok = a >= total
    u = [a-total,b,r+total,c] if ok else s
    trace = [['fee',[0]*4,[0]*4,n,cost,1], ['reserve',s,u,total,0,int(ok)]]
    if ok and variant != 'skip_risk':
        trace.append(['risk',u,u,n,0,int(risk)])
    success = ok and (risk or variant == 'skip_risk')
    final = s
    if success:
        final = [a-total,b+n,r,c+cost]
        trace.append(['settle',u,final,n,cost,1])
    elif ok:
        retained = cost if variant == 'omit_fee_refund' else 0
        final = [a-retained,b,r+retained,c]
        trace.append(['refund',u,final,total-retained,0,1])
    return dict(trace=trace,success=success,final=final)


def history(result):
    return result['success'],result['final'],[x[0] for x in result['trace']]


def bank(root):
    expected = {'reference':(0,0,0),'equivalent_fee':(0,0,0),'skip_risk':(288,288,0),
                'omit_fee_refund':(144,144,144),'fee_floor':(160,240,0)}
    keys = set()
    counts = Counter()
    for x in rows(root):
        s,n,risk,v = x['initial'],x['amount'],x['risk'],x['variant']
        key = (x['family'],*s,n,risk,v)
        assert key not in keys
        keys.add(key)
        actual = x['actual']
        assert actual == transfer(s,n,risk,v) and sum(actual['final']) == sum(s)
        if x['family'] == 'archive':
            ref = transfer(s,n,risk,'reference')
            counts[v,0] += history(actual) != history(ref)
            counts[v,1] += actual != ref
            counts[v,2] += actual['final'][2] != s[2]
    roster = {('canonical',10000,2000,7,0,3000,r,v) for r,v in product([False,True],expected)}
    for n in [1,99,100,101,999,3000,4999,5000,5001]:
        cost = min(50,(n+99)//100)
        roster.update(product(['archive'],range(n+cost-1,n+cost+2),[0,2],[0,7],[0,5],
                              [n],[False,True],expected))
    assert keys == roster
    for v in expected:
        assert tuple(counts[v,i] for i in range(3)) == expected[v]


def pipe(root):
    cases = Counter()
    seen = set()
    short = reversed_bytes = 0
    for row in rows(root):
        k = row['case']
        cases[k] += 1
        p = bytes.fromhex(row['payload'])
        c,w,t = row['consumed'],row['written_before'],row['target']
        tape = row['tape']
        key = (k,p,c,w,t,str(tape))
        assert key not in seen
        seen.add(key)
        assert 0 <= w <= c <= t <= len(p)
        trace = []
        reason = 0
        for op,ret in tape:
            assert reason == 0 and w < t and op == (2 if w<c else 1)
            request = p[w:c] if op == 2 else b''
            size = c-w if op == 2 else t-c
            trace.append([op,size,request.hex(),ret])
            if ret > 0:
                if op == 1:
                    length = ret % 8
                    assert length and ret >> 3 == int.from_bytes(p[c:c+length],"little")
                    ret = length
                assert ret <= size
                if op == 2:
                    w += ret
                else:
                    c += ret
            elif ret != -4:
                reason = {0:1 if op==1 else 3,-32:2,-22:4}[ret]
        assert reason or w == t
        actual = dict(trace=trace,pending=p[w:c].hex(),sink=p[:w].hex(),
                      written=w,reason=reason,foreign_tape_error=0)
        assert row['actual'] == actual
        if k == 'positive_write':
            take = tape[0][1]
            chunk = p[row['written_before']:row['written_before']+take]
            reversed_bytes += chunk != chunk[::-1]
            wrong = row['early_success']
            assert (wrong != actual) == (w<c)
            short += wrong != actual
    assert cases == dict(boundary=1023,read=454,positive_write=1538,broken_pipe=702,
                         write_eintr=702,no_progress=702,full_transfer=63,
                         unexpected_read_result=1,unexpected_write_result=1)
    assert (short,reversed_bytes) == (836,454)


def seed_checks(root):
    archive = json.loads((root/'evidence.json').read_bytes())
    for seed,observed in zip([37,91],archive['raw_run_variants'],strict=True):
        raw = (root/f'raw-{seed}.json').read_bytes()
        record = json.loads(raw)
        assert sha256(raw).hexdigest()==observed['receipt_sha256']
        build = record['build']
        assert build.pop('build_snapshot_id')==build['snapshot_id']
        for k in ('snapshot_id','native_elf_sha256'):
            assert build.pop(k)==observed[k]
        assert dict(record,raw_run_variants=archive['raw_run_variants'])==archive
    for name,expected in archive['inputs'].items():
        from pathlib import Path
        path = Path(name)
        if name.endswith('transfer.body.txt'):
            content = json.loads((root/'transfer.body.json').read_bytes())['canonicalBody'].encode()
        elif path == root/'run.py' and 'CF-008' in name:
            # Reverse just the two packaging edits seen at 3794e115. The
            # original receipt supplies the independently pinned target hash.
            content = path.read_bytes().replace(
                b'json.loads((HERE / "transfer.body.json").read_text())["canonicalBody"]',
                b'(HERE / "transfer.body.txt").read_text()').replace(b'transfer.body.json',b'transfer.body.txt')
        else:
            content = path.read_bytes()
        assert sha256(content).hexdigest()==expected,name
