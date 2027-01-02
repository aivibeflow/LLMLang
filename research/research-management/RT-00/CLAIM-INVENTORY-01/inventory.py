"""Run from repository root. Rebuild the residual map from immutable Git inputs."""
from collections import Counter, defaultdict
from hashlib import sha1, sha256
from pathlib import Path
from subprocess import check_output
import json
import re
import sys

if not __debug__:
    raise RuntimeError("assertions required")

BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
HERE = Path(__file__).resolve().parent.relative_to(Path.cwd())
OLD = HERE.parent / 'MARKDOWN-COVERAGE-RT27-01'
P = Path('research/language-design/RT-01/AGENT-MARKER-PAIR-01')
Q = Path('research/runtime-and-systems/RT-38/PC99-SMP-HANDOFF-01')


def git(*args):
    return check_output(['git', *map(str, args)])


def read(path):
    return git('cat-file', 'blob', BASE + ':' + str(path))


def digest(lines, a, b):
    assert 1 <= a <= b <= len(lines)
    return sha256('\n'.join(lines[a-1:b]).encode()).hexdigest()


def roster():
    assert git('rev-parse', BASE+':research').strip() == b'426c4486c9ee80b6ae3a73b73bf8c6ab5eb51958'
    entries = {}
    for row in git('ls-tree', '-rzl', BASE, 'research').split(b'\0')[:-1]:
        header, path = row.decode().split('\t', 1)
        _, kind, oid, size = header.split()
        assert kind == 'blob' and path not in entries
        entries[path] = (oid, int(size))
    flat = git('ls-tree', '-rz', '--name-only', BASE+':research').decode().split('\0')[:-1]
    assert list(entries) == ['research/'+f for f in flat]
    return entries


def protected(path):
    return re.search(r'answer.key|organizer|hold.out|private|hidden|not.for.participant', path, re.I)


def carry(entries):
    scopes, stale, templates = {}, [], set()
    ledgers = json.loads(read(OLD/'partition-summary.json'))['audit_ledgers']
    for path, oid in ledgers.values():
        assert entries[path][0] == oid
    old = set()
    for i in range(1, 4):
        source = OLD/f'partition-{i}.json'
        assert git('rev-parse', 'a41d1d1c6fbdb1f99e607b7204bc10c90865ab6b:'+str(source)).decode().strip() == entries[str(source)][0]
        for path, oid, status, n, spans, *_ in json.loads(read(source)):
            assert path not in old
            old.add(path)
            if entries.get(path, [None])[0] != oid:
                stale.append([path, oid, spans])
            elif status == 'excluded_template':
                templates.add(path)
            elif spans:
                assert not protected(path)
                assert len(read(path).decode().splitlines()) == n
                assert all(k in ledgers and 1 <= lo <= hi <= n for k, _, lo, hi in spans)
                scopes[path] = [spans, []]
    assert len(old) == 2036
    for name, oid, key, other in [
        ('RT30-TRANSLATION-CLAIMS-01','cdf4369dfe03d529a755a77475560801bd27ac09','ledger','nonclaim_ranges'),
        ('RT13-FFI-CLAIM-FAMILY-01','4d6e1a2ea051244fa6ce7848952d78983530cedf','source_scopes','scaffold_ranges')]:
        source = HERE.parent/name/'evidence.json'
        assert entries[str(source)][0] == oid
        for doc in json.loads(read(source))[key]:
            path = doc['path']
            assert path not in scopes and not protected(path) and entries[path][0] == doc['blob']
            lines = read(path).decode().splitlines()
            spans = []
            for claim in doc['claims']:
                assert digest(lines, *claim['lines']) == claim['slice_sha256']
                spans.append([name, claim['id'], *claim['lines']])
            assert sorted(i for a,b in [*doc[other], *(s[2:] for s in spans)]
                          for i in range(a,b+1)) == list(range(1,len(lines)+1))
            scopes[path] = [spans, doc[other]]
    return scopes, templates, stale, old


def residual(n, spans, other):
    used = set()
    for lo, hi in [*other, *(s[2:] for s in spans)]:
        assert 1 <= lo <= hi <= n
        used.update(range(lo, hi+1))
    gaps = []
    for i in range(1,n+1):
        if i in used:
            continue
        if gaps and gaps[-1][1] == i-1:
            gaps[-1][1] = i
        else:
            gaps.append([i,i])
    assert len(used)+sum(b-a+1 for a,b in gaps) == n
    return gaps


def publish(path, text):
    if sys.argv[1:] == ['--write']:
        path.write_text(text)
    assert path.read_text() == text, path


def main():
    entries = roster()
    scopes, templates, stale, old = carry(entries)
    previous_paths = len(scopes)
    previous_spans = sum(len(v[0]) for v in scopes.values())
    current = set()
    for c in json.loads((HERE/'claims.json').read_text()):
        path = c['path']
        assert entries[path][0] == c['blob']
        if path not in current:
            assert path not in scopes
            scopes[path] = [[],[]]
            current.add(path)
        scopes[path][0].append([HERE.name,c['id'],*c['lines']])
    assert current == {str(x/'REPORT.md') for x in (P,Q)}
    counts = defaultdict(Counter)
    rows = []
    for path, (oid,size) in entries.items():
        parts = path.split('/')
        group = '/'.join(parts[1:min(3,len(parts)-1)]) or '(root)'
        spans, other = scopes.get(path, ([],[]))
        n = gaps = None
        if protected(path):
            status = 'metadata'
        elif path in templates:
            status = 'template'
        elif not path.lower().endswith('.md'):
            status = 'artifact-pending'
        else:
            raw = Path(path).read_bytes() if Path(path).is_file() else read(path)
            n = len(raw.decode().splitlines())
            if sha1(b'blob '+str(len(raw)).encode()+b'\0'+raw).hexdigest() != oid:
                n = len(read(path).decode().splitlines())
            gaps = residual(n,spans,other)
            status = 'partial' if spans and gaps else 'prior' if spans else 'pending'
        if path in current:
            assert status == 'prior'
            status = 'new'
        counts[group][status] += 1
        rows.append([group,path,oid,size,status,n,spans,other,gaps])
    assert [row[1] for row in rows] == list(entries)
    summary = dict(total=len(entries), groups=counts, totals=sum(counts.values(),Counter()),
                   stale=stale, previous_paths=previous_paths,
                   previous_spans=previous_spans,
                   added_md=sum(p.lower().endswith('.md') and p not in old for p in entries))
    publish(HERE/'inventory.jsonl',''.join(json.dumps(r,separators=(',',':'))+'\n' for r in rows))
    publish(HERE/'summary.json',json.dumps(summary,indent=2,sort_keys=True)+'\n')
    print(summary['totals'],len(stale),summary['previous_paths'],summary['previous_spans'])


if __name__ == '__main__':
    main()
