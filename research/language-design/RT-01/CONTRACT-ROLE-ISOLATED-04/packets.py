"""Organizer only. Materialize one self-contained text message per role."""
import json
import re
import subprocess
import sys
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / 'CONTRACT-ROLE-ASTRA-03'
CLI = HERE.parents[3] / 'agent-test-tasks/assignment.py'
INSTRUCTION = """Use only the brief and source below. No tools, links, searches, memory,
file operations or outside help. Return only the requested first Markdown
document in this reply (the organizer saves it), at most 12000 UTF-8 bytes.
Address every numbered rule. Authors give exact numbered predicates or a
decision table. Auditors judge every supplied clause and their conjunction,
including alternatives. Separately judge the frozen implementation against
public requirements and, if present, supplied clauses. Justify clean findings.
For discrepancies give legal inputs, required and actual or permitted outcomes.
Do not patch, execute, rewrite supplied clauses or provide tests."""
ORDER = ['author', 'auditor'] + sorted(
    [f'T{i}' for i in range(56, 70)], key=lambda x: sha256(('RT01-04/' + x).encode()).digest())


def require(ok, why):
    if not ok:
        raise ValueError(why)


def digest(raw):
    return sha256(raw).hexdigest()


def check(task, folder, output, raw):
    (folder / output).write_bytes(raw)
    return json.loads(subprocess.check_output(
        [sys.executable, '-B', CLI, task, '--check', folder]))


def packets(temp):
    roster = subprocess.check_output([sys.executable, '-B', OLD / 'prepare.py', temp])
    require(roster == (OLD / 'roster.txt').read_bytes(), 'changed official inputs')
    starts = {x['task_id']: x for x in map(json.loads, roster.splitlines()[:14])}
    rows = []
    for task in ORDER:
        folder = temp / task
        files = sorted(folder.iterdir(), key=lambda p: p.name != 'brief.md')
        brief, source = files
        prompt = INSTRUCTION.encode() + b'\n'
        for p in files:
            prompt += f'\n--- {p.name} ---\n'.encode() + p.read_bytes() + b'\n'
        require(len(prompt) <= 16000, task)
        rules = re.findall(r'^- ([PLR]\d+)\.', brief.read_text(), re.M)
        if task in starts:
            require(rules, task)
        rows.append(dict(task=task, prompt=digest(prompt), bytes=len(prompt),
                         start=starts.get(task), rules=rules or ['G1','G2','G3','G4']))
        yield rows[-1], prompt
    require(rows == json.loads((HERE / 'roster.json').read_bytes()), 'roster mismatch')


if __name__ == '__main__':
    out = Path(sys.argv[1])
    with TemporaryDirectory() as d:
        bundle = list(packets(Path(d) / 'roles'))
    out.mkdir(mode=0o700)
    for row, prompt in bundle:
        (out / row['task']).write_bytes(prompt)
