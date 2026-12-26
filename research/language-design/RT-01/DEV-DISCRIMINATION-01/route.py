"""Prepare public review cards from the actual assignment CLI and reserve private design slots."""
import csv
import json
from hashlib import sha256
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
TASKS = HERE.parents[3] / 'agent-test-tasks'
BASE = '7816eac18c32aa153386b355a00122c21fb4e4fd'


def pin(data):
    return sha256(data).hexdigest()


def require(test, why):
    if not test:
        raise ValueError(why)


def grid():
    rows = {}
    for line in (TASKS / 'VARIANTS.md').read_text().splitlines():
        if line.startswith('| T') and line[3:5].isdigit():
            _, task, factors, conditions, _ = line.split('|')
            task = task.strip()
            changes = factors.strip().split(', ')
            settings = conditions.strip().split(' or ')
            require(task not in rows and len(set(changes)) == len(changes) == 5
                    and len(set(settings)) == len(settings) == 2, task)
            rows[task] = [(a, b) for a in changes for b in settings]
    require(list(rows) == [f'T{i:02}' for i in range(1,70)], 'grid')
    return rows


def probes():
    with (HERE / 'probes.tsv').open() as f:
        data = list(csv.DictReader(f, delimiter='\t'))
    require([r['task'] for r in data] == list(grid()), 'probe order')
    for p in data:
        require(len(p) == 5 and all(p.values()) and p['required'] != p['forbidden'], p)
    return data


def packets(task):
    return [subprocess.check_output([sys.executable, '-B', TASKS / 'assignment.py', task, *args])
            for args in ([['--release', str(i)] for i in range(1,6)] if task == 'T30' else [[]])]


def generate(out):
    out.mkdir(mode=0o700)
    cards = out / 'public'
    cards.mkdir()
    index = []
    for p in probes():
        task = p['task']
        exports = packets(task)
        require(p['anchor'].encode() in exports[0], task)
        # Reviewers never see which of the two observations the organizer prefers.
        choices = [p['required'], p['forbidden']]
        if int(pin(('development-01/' + task).encode()), 16) % 2:
            choices.reverse()
        prompt = (exports[0] + b'\nIndependent starter review. For this fixture, which observation is required? '
                  b'Give A, B, ambiguous or unavailable. Cite the operative rule, necessary initial '
                  b'conditions and any missing starter dependency. Do not repair the task.\n'
                  + json.dumps([p['fixture'], *choices], ensure_ascii=False).encode() + b'\n')
        (cards / task).write_bytes(prompt)
        index.append(dict(task=task, releases=list(map(pin, exports)), card=pin(prompt),
                          answer='AB'[choices.index(p['required'])], bytes=len(prompt)))
    (out / 'key.json').write_text(json.dumps(index, indent=2) + '\n')
    plan = [dict(parent=BASE, task=t, cell=f'{t}-{i:02}', change=x, condition=y,
                 cluster=t if t < 'T56' else f'pair-{int(t[1:])//2}')
            for t, pairs in grid().items() for i, (x,y) in enumerate(pairs,1)]
    (out / 'requests.json').write_text(json.dumps(plan, indent=2) + '\n')


if __name__ == '__main__':
    generate(Path(sys.argv[1]))
