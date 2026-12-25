"""Prepare disjoint qualification and preflight the exact public pairs."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys

here = Path(__file__).resolve().parent
root = here.parents[3]
base = Path(sys.argv[1]).resolve()
base.mkdir(exist_ok=False)
glass = json.loads((here.parent / 'CONTRACT-ROLE-NATURAL-QWEN-02/qualification.json').read_bytes())
for role in ('author', 'auditor'):
    path = base / role
    path.mkdir()
    job = ('Specify a numbered contract. ' if role == 'author' else
           'Audit each clause and the whole contract. ' + glass['candidate'])
    (path / 'brief.md').write_text(glass['brief'] + '\n' + job + '\nJudge the body separately.\n')
    (path / 'rack.py').write_text(glass['body'])
for i in range(56, 70):
    path = base / f'T{i}'
    cmd = [sys.executable, '-B', str(root / 'agent-test-tasks/assignment.py'), path.name]
    def receipt(option, directory):
        return json.loads(subprocess.check_output(cmd + [option, directory]))
    start = receipt('--prepare', path)
    probe = base / f'probe{i}'
    assert receipt('--prepare', probe) == start
    (probe / start['output']).write_text('# Transport probe only\n')
    assert receipt('--check', probe)['baseline_sha256'] == start['baseline_sha256']
    print(json.dumps(start, sort_keys=True))
for path in sorted(base.glob('*/*')):
    path.chmod(0o444)
    if not path.parent.name.startswith('probe'):
        print(path.relative_to(base), hashlib.sha256(path.read_bytes()).hexdigest())
