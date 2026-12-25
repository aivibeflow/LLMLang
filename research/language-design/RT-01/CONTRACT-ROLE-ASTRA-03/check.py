"""Rebuild official candidate digests and independently check scalar witnesses."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

here = Path(__file__).resolve().parent
with TemporaryDirectory() as tmp:
    assert subprocess.check_output([sys.executable, '-B', here / 'prepare.py', Path(tmp) / 'fresh']) == (
        here / 'roster.txt').read_bytes()

lines = (here / 'roster.txt').read_text().splitlines()
inputs = dict(line.split() for line in lines[14:])
answers = [json.loads(line) for line in (here / 'first.jsonl').read_text().splitlines()]
assert len(answers) == 14
for i, answer in enumerate(answers):
    start = json.loads(lines[i])
    task = f'T{56+i}'
    assert task == answer['role'] == start['task_id']
    assert 0 < answer['bytes'] <= 12000
    manifest = {path.split('/')[1]: digest for path, digest in inputs.items() if path.startswith(task + '/')}
    assert len(manifest) == 2
    manifest[start['output']] = answer['sha256']
    candidate = sha256(json.dumps(manifest, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
    assert answer['receipt'] == dict(start, candidate_sha256=candidate)
print('14 candidates', sum(x['bytes'] for x in answers), 'bytes')

native = (here / 'native.txt').read_text().splitlines()
assert len(native) == 15
for i, (x, required) in enumerate([(1000, 1), (5, 1), (126, 0), (0, 0), (0, 0), (0, 0), (0, 0)]):
    reference, negative = map(json.loads, native[1+2*i:3+2*i])
    assert reference[0] == negative[0] and reference[3] != negative[3]
    assert reference[1:3] == ['reference', 'VERIFIED'] and not reference[4]
    assert negative[1:3] == ['negative', 'REJECTED']
    assert negative[4] == [dict(arguments={'x': x}, kind='body-postcondition',
                                observed_outcome={'error': None, 'value': 1-required}, status='confirmed-source')]
print('7 reference / negative pairs')

# Verify the complete role roster before reporting any aggregate.
assert len({row['sha256'] for row in answers}) == 14
assert len({row['receipt']['candidate_sha256'] for row in answers}) == 14

# Authorized local review only. No answer text is printed or stored.
if len(sys.argv) == 2:
    private = Path(sys.argv[1]).resolve()
    for answer in answers:
        packet = private / answer['role']
        raw = (packet / answer['receipt']['output']).read_bytes()
        assert len(raw) == answer['bytes'] and sha256(raw).hexdigest() == answer['sha256']
        replay = subprocess.check_output([sys.executable, '-B', here.parents[3] / 'agent-test-tasks/assignment.py',
                                          answer['role'], '--check', packet])
        assert json.loads(replay) == answer['receipt']
    print('14 private first submissions matched')
