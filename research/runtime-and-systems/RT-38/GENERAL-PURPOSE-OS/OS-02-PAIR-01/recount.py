"""Read the archived failure and observations, without invoking the guest or controls."""
from pathlib import Path
import gzip
import hashlib
import json

raw = Path(__file__).resolve().parent / 'raw'


def read(name):
    return json.loads((raw / name).read_bytes())


def check(ok, subject):
    if not ok:
        raise ValueError(subject)


serial = gzip.decompress((raw / 'serial.log.gz').read_bytes())
for entry in (raw / 'SHA256SUMS').read_text().splitlines():
    digest, name = entry.split()
    data = serial if name == 'serial.log' else (raw / name).read_bytes()
    check(hashlib.sha256(data).hexdigest() == digest, name)
approval = read('approval.json')
check(hashlib.sha256((raw / 'manifest.json').read_bytes()).hexdigest() ==
      approval['manifest_sha256'], 'manifest')
manifest = read('manifest.json')
check(len(manifest) == 7, 'manifest size')
for row in manifest:
    content = (raw.parent / Path(row['path']).name).read_bytes()
    check(len(content) == row['length'] and hashlib.sha256(content).hexdigest() == row['sha256'], row)
state = read('preflight.json')
check(all(approval[k] == state[k] for k in ('revision', 'tree', 'parent')), 'pin')
check(state['remote'].split() == [approval['revision'], approval['ref']], 'remote')
check(read('identity.json') == dict(read('prepare.stdout'), revision=approval['revision']), 'identity')
check(read('identity.json')['pins'] == read('../pins.json'), 'images')
print('available bytes', min(state['host_available'], state['cgroup_limit'] - state['cgroup_current']),
      'free disk', state['disk_free'])
commands = [json.loads(s) for s in (raw / 'commands.jsonl').read_text().splitlines()]
check([(c['argv'][4], c['exit']) for c in commands] ==
      [('prepare.py', 0), ('collect.py', 0), ('audit.py', 1)], 'stage exits')
print('command ns', sum(c['elapsed_ns'] for c in commands), 'stop', read('stop.json'))
lines = serial.decode().splitlines()
rows = [s.split() for s in lines if s.startswith('PAIR ')]
print('serial bytes', len(serial), 'receipts', len(rows))
print('startup failures', sum('Failed to allocate object' in s for s in
                              lines[:lines.index('Starting test suite sel4test')]))
for arm in ('0', '1'):
    events = [r for r in rows if r[1] == arm]
    print('arm', arm, 'rows', len(events))
    for owner, op in [('0', 'begin'), ('2', 'pending'), ('3', 'pending'), ('3', 'address'),
                      ('1', 'reread'), ('0', 'reuse'), ('0', 'return')]:
        print(owner, op, [int(r[7]) for r in events if r[2:4] == [owner, op]])
    print('nonzero replies', [r[2:] for r in events if r[6] != '0'])
    print('parent slots taken/freed', [sum(r[3] == op for r in events) for op in ('take', 'free')])
first = next(i for i, s in enumerate(lines) if s.startswith('PAIR 0 2 central '))
check('Insufficient memory' in lines[first + 2] and lines[first + 3].endswith(' 10 0'), 'diagnostic')
print('diagnostic line', first + 3, 'pressure receipt line', first + 4)
completed = (raw / 'audit.stdout').read_text().splitlines()
check(completed == [s + ' rejected' for s in ('omit', 'duplicate', 'order', 'policy')], 'controls')
check('require(row[6] == "10", row)' in (raw / 'audit.stderr').read_text(), 'failure')
print('registered audit failed after', len(completed), 'rejections. No policy decision.')
