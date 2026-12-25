"""Independent Git population, provenance and adversarial checks. No renderer imports."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from io import BytesIO
import gzip
import json
from pathlib import Path
from subprocess import check_output

if not __debug__:
    raise RuntimeError('assertions required')

HOME = Path(__file__).resolve().parent
BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PRIOR = '4706565214c9615d8d1d65372b368296d59f7bc3'
ROOT = 'research/formal-verification/RT-33/'
PRE = 'research/research-management/RT-00/FORMAL-CLAIMS-01/residual.jsonl'


def git(*args):
    return check_output(['git', *args])


def digest(b):
    return sha256(b).hexdigest()


def get_objects(keys):
    raw = BytesIO(check_output(['git','cat-file','--batch'], input=''.join(
        k+'\n' for k in keys).encode()))
    blobs = {}
    for key in keys:
        oid, kind, size = raw.readline().decode().split()
        assert kind == 'blob'
        blobs[key] = (oid, raw.read(int(size)))
        assert raw.read(1) == b'\n'
    assert not raw.read()
    return blobs


def partition(ledger, remaining, old, files):
    assert ledger['base'] == BASE and ledger['root'] == ROOT
    assert remaining == [r for r in old if not r[1].startswith(ROOT)]
    target = [r[1][len(ROOT):] for r in old if r[1].startswith(ROOT)]
    assert target == list(files)
    for row in old:
        if row[1].startswith(ROOT):
            oid, b = files[row[1][len(ROOT):]]
            assert [oid,len(b)] == row[2:4] and row[6:8] == [[],[]]
    docs = ledger['documents']
    assert [d['path'] for d in docs] == sorted(p for p in target if p.endswith('.md'))
    assert len(docs) == 173 and len(target) == 1036
    assert len(remaining) == 1531 and sum(len(r[6]) for r in remaining) == 66
    assert sum(y-x+1 for r in remaining for x,y in (r[8] or [])) == 16644


def subjects(ledger, files, authored):
    packages = ledger['packages']
    assert {r['package'] for r in ledger['documents']} == set(packages) | {None}
    assert len(packages) == 153
    seen = {}
    paths = []
    for k, rows in sorted(packages.items()):
        for file, oid, length, sha, previous in rows:
            path = k+'/'+file
            named, b = files[path]
            assert [oid,length,sha] == [named,len(b),digest(b)]
            assert seen.get(sha) == previous
            seen.setdefault(sha,path)
            paths.append(path)
    assert sorted(paths) == sorted(p for p in files if not p.endswith('.md'))
    assert len(seen) == 839 and len(paths) == 863
    groups = checked = total = 0
    for i, d in enumerate(ledger['documents'],1):
        path = d['path']
        oid, raw = files[path]
        assert d['number'] == i and d['blob'] == oid and d['sha256'] == digest(raw)
        body = raw.decode()
        bundle = d['package']
        if bundle:
            assert bundle in body or path.startswith(bundle+'/') or bundle[:-3] in path
        lines = body.splitlines()
        index, kind, *expected, limit, fail, decision = authored[i-1].split('|')
        assert i == int(index) and kind == d['evidence']
        assert [limit,fail,decision] == [d['limitation'],d['falsifier'],d['decision']]
        assert d['outcome'] and len(expected) == len(d['groups'])
        intervals = []
        for j, g in enumerate(d['groups'],1):
            begin,end = g['span']
            assert g['id'] == f'{i}.{j}' and 1 <= begin <= end <= len(lines)
            intervals.extend(range(begin,end+1))
            assert digest('\n'.join(lines[begin-1:end]).encode()) == g['sha256']
            prefix = str(end)+':' if j < len(expected) else ''
            assert prefix + g['proposition'] == expected[j-1]
            groups += 1
            checked += 'recomputed' in g
        assert intervals == list(range(1,len(lines)+1))
        total += len(lines)
    assert (groups,checked,total) == (355,24,12704)


def historical(ledger, files):
    shared = []
    for path, row in ledger['history'].items():
        raw = git('show', BASE+':'+path)
        assert digest(raw) == row['receipt_sha256']
        prior = json.loads(raw)
        entries = prior.get('input_sha256') or prior.get('inputs') or prior['git_inputs']
        expected = {}
        for name, data in entries.items():
            if ROOT in name:
                rev, _, p = name.rpartition(':')
                expected[(rev or row['pin'])+':'+p] = data if isinstance(data,str) else data['sha256']
        assert len(expected) == len(row['inputs'])
        blobs = get_objects(expected)
        for rev, key, value, status in row['inputs']:
            name = rev+':'+ROOT+key
            assert expected.pop(name) == value == digest(files[key][1]) and status == 'same'
            assert blobs[name] == files[key]
            shared.append(key)
        assert not expected
    assert len(shared) == 60 and len(set(shared)) == 56


def rejects(test, *args):
    try:
        test(*args)
    except AssertionError:
        return
    raise RuntimeError('mutation accepted')


def negative(ledger, residual, old, files, authored):
    for altered in (residual[1:], residual+[residual[0]]):
        rejects(partition,ledger,altered,old,files)
    for field, value in [('blob','0'*40), ('number',3), ('decision','unrelated'),
                         ('falsifier','none'), ('evidence','plan'), ('limitation','unbounded')]:
        changed = deepcopy(ledger)
        changed['documents'][1][field] = value
        rejects(subjects,changed,files,authored)
    for field,value in [('span',[2,42]), ('proposition','accepted'), ('sha256','0'*64)]:
        changed = deepcopy(ledger)
        changed['documents'][0]['groups'][0][field] = value
        rejects(subjects,changed,files,authored)
    # Exercise the actual predicates with modified observations after the hash layer.
    import controls
    def altered(path, edit):
        def read(p):
            b = files[p][1]
            if p.endswith('.gz'):
                b = gzip.decompress(b)
            if p.endswith('.tsv'):
                return b
            data = list(map(json.loads,b.splitlines())) if 'jsonl' in p else json.loads(b)
            if p == path:
                edit(data)
            return data
        return read
    rejects(controls.optimization,altered('DPLL-TWO-BOOLEAN-01/evidence.json',
            lambda d:d['canonical'][0].__setitem__(1,0)))
    rejects(controls.optimization,altered('SAT-OPT-01/receipt/raw.jsonl.gz',
            lambda d:d[1].__setitem__(4,[False,False])))
    for edit in (lambda m:m['rows'].pop(), lambda m:m['rows'][6].update(stdout='unsat\n'),
                 lambda m:m['rows'][0].update(subject='assert_bad'),
                 lambda m:m['rows'].__setitem__(1,m['rows'][0])):
        rejects(controls.intervals,altered('VCG-FAMILY-MATRIX-01/matrix.gz',edit))
    rejects(controls.arrays,altered('SMT-ARRAY-FRAME-01/evidence.json',
            lambda d:d['sort_controls']['index_sort']['engines']['z3'].update(exit=0,stdout='sat\n')))
    rejects(controls.arrays,altered('SMT-EXACT-COHORT-01/evidence.json',
            lambda d:d['cases']['QF_BV']['independent_oracle_rows'].pop()))


def main():
    raw = (HOME/'ledger.json').read_bytes()
    assert digest(raw) == '785cb560f11093d18beeec59a5c6f96f0ac9df2336e28c3a041559059cf29120'
    ledger = json.loads(raw)
    classes = (HOME/'evidence.psv').read_bytes()
    assert digest(classes) == '614047d8ce1c848f09559ef4ac33a3add428a34f994e65c703e7bf169a47a847'
    ids = Counter()
    for line in classes.decode().splitlines():
        title, group, restriction = line.split('|')
        assert title and restriction
        ids.update(map(int,group.split(',')))
    assert ids == Counter(range(1,174))
    old = list(map(json.loads,git('show', PRIOR+':'+PRE).splitlines()))
    residual = list(map(json.loads,(HOME/'residual.jsonl').read_bytes().splitlines()))
    authored = (HOME/'claims.psv').read_text().splitlines()
    names = git('ls-tree','--name-only','-r', BASE,'--',ROOT).decode().splitlines()
    objects = get_objects([BASE+':'+p for p in names])
    files = {p[len(ROOT):]:objects[BASE+':'+p] for p in names}
    partition(ledger,residual,old,files)
    subjects(ledger,files,authored)
    historical(ledger,files)
    negative(ledger,residual,old,files,authored)
    print('173 documents, 355 groups, 153 packages, 60 historical references, 19 mutations passed')


if __name__ == '__main__':
    main()
