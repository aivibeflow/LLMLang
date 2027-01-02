"""Post-run integrity, reviewer scheduling and contrasts on archived public bytes only."""
import gzip
from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
E = HERE / 'evidence'
ROOT = HERE.parents[3]


def verify(ok, what):
    if not ok:
        raise ValueError(what)


def pin(raw):
    return sha256(raw).hexdigest()


def summary():
    hashes = {k:v for v,k in (line.split() for line in (E/'SHA256SUMS').read_text().splitlines())}
    source = json.loads((HERE.parent/'PUBLIC-ASSIGNMENT-PREFLIGHT-01/evidence.json').read_bytes())
    raw = json.loads(gzip.decompress((E/'cards.json.gz').read_bytes()))
    subjects = json.loads((E/'subjects.json').read_bytes())
    tasks = [f'T{i:02}' for i in range(1,70)]
    verify(list(raw) == tasks == [r['task'] for r in subjects], 'public order')
    for name in ['payments.jsonl','differences.json','review.log','execution.log']:
        if name == 'execution.log':
            data = gzip.decompress((E/'execution.log.gz').read_bytes())
            verify(data.count(b'\nexit 0\n') == 4, 'exits')
        else:
            data = (E/('preflight.txt' if name == 'review.log' else name)).read_bytes()
        verify(pin(data) == hashes[name], name)
    requests = gzip.decompress((E/'requests.json.gz').read_bytes())
    verify(pin(requests) == hashes['dev/requests.json'], 'work orders')
    plan = json.loads(requests)
    verify([p['cell'] for p in plan] == [f'{t}-{n:02}' for t in tasks for n in range(1,11)], 'cells')
    classes = {}
    cards = []
    slots = {}
    for i, row in enumerate(subjects,1):
        task = row['task']
        data = raw[task].encode()
        verify(pin(data) == row['card'] == hashes['dev/public/'+task] and len(data)==row['bytes'], task)
        ref = source['records'][task]
        verify(pin((ROOT/ref['source']).read_bytes()) == ref['source_sha256'], task)
        verify(row['releases'] == [x['public_brief_sha256'] for x in ref['rendered_releases']], task)
        if ref['starting_files']:
            role = ref['frozen_role']
            verify(pin((ROOT/'agent-test-tasks/examples/projects'/role['project']).read_bytes())
                   == role['project_sha256'],task)
        classes.setdefault(ref['starter_class'],[]).append(task)
        cards.append(row['card'])
        slots[task] = dict(card=row['card'], A=dict(order=i,status='missing'),
                           B=dict(order=70-i,status='missing'))
    verify(len(set(cards)) == 69 and len({x for r in subjects for x in r['releases']}) == 73,'unique')
    rows = [json.loads(line) for line in (E/'payments.jsonl').read_text().splitlines()]
    verify(len(rows)==40,'payment roster')
    diffs = json.loads((E/'differences.json').read_bytes())
    by_field = {}
    for j,mode in enumerate(['position','line','increment'],1):
        results = {field:[] for field in ['discount','paid','total','target','refund']}
        for i in range(0,40,4):
            case, base, expected = rows[i]
            other, m, observed = rows[i+j]
            verify(case==other and base=='none' and m==mode, 'payment subject')
            for field,x,y in zip(results,expected,observed,strict=True):
                if x != y:
                    results[field].append(i//4+1)
        verify(sorted(set().union(*results.values())) == diffs[mode],mode)
        by_field[mode] = results
    return dict(classes=classes, dispatch=slots, bytes=sum(x['bytes'] for x in subjects), fields=by_field)


if __name__ == '__main__':
    print(json.dumps(summary(),indent=2))
