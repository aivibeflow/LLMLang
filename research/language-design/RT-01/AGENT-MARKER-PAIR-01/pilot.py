"""Run from repository root with a corrected public projection in GATE."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SERVER = ROOT / 'draft/build/server/target/debug/llmlang-server'
MODEL = Path(os.environ['MODEL']).resolve()
OUT = Path(os.environ['OUT']).resolve()
sys.path.insert(0, os.environ['GATE'])
import gate as g

SERVER_HASH = '56c95df5978fffa562ee7d1444014f50dd44b90dc2dbad17a0926481cac29354'
MODEL_HASH = 'ac2d97712095a558e31573f62f466a3f9d93990898b0ec79d7c974c1780d524a'
dev, held = g.PROJECTS
ORDER = [(dev, 'semantic'), (dev, 'text'), (held, 'text'), (held, 'semantic')]


def prompt(name, arm, source):
    task = g.PROJECTS[name]
    lines = [line.strip() for line in source.splitlines() if task['body_old'] in line]
    assert len(lines) == 1
    rows = [bytes.fromhex(x['stdout']).decode().rstrip('\n') for x in g.BASE[name] if x.get('stdout')]
    common = task['brief'].split(' BODY')[0] + '\nSource excerpt:\n' + lines[0]
    common += '\nNonempty stdout lines:\n' + '\n'.join(rows)
    form = ('Send exactly two JSON lines to replace the marker in the body and all matching stdout fields. Format:\n'
            '{"target":"body","old":"OLD","new":"NEW"}\n{"target":"stdout","old":"OLD","new":"NEW"}'
            if arm == 'semantic' else
            'Send exactly two sed commands to replace the marker in the source file and all matching lines in the stdout file. Format:\n'
            "sed 's/OLD/NEW/g' body\nsed 's/OLD/NEW/g' stdout")
    return ('<|im_start|>user\n' + common + '\n' + form +
            '\nReplace OLD and NEW with the literal marker strings only. Return just the two lines. No markdown or commentary. /no_think'
            '<|im_end|>\n<|im_start|>assistant\n<think>\n\n</think>\n\n')


def reference(name, arm):
    old, new = [g.PROJECTS[name][k] for k in ('body_old', 'body_new')]
    return '\n'.join(json.dumps(dict(target=t, old=old, new=new), separators=(',', ':'))
                     if arm == 'semantic' else f"sed 's/{old}/{new}/g' {t}" for t in ('body', 'stdout'))


def parse(arm, answer):
    def unique(items):
        if len(dict(items)) != len(items):
            raise ValueError
        return dict(items)
    edits = {}
    for line in answer.strip().splitlines():
        if arm == 'semantic':
            op = json.loads(line, object_pairs_hook=unique)
            if not isinstance(op, dict) or set(op) != {'target', 'old', 'new'}:
                raise ValueError
            t, a, b = map(op.get, ('target', 'old', 'new'))
        else:
            m = re.fullmatch("sed 's/([a-z ]+)/([a-z ]+)/g' (body|stdout)", line)
            if not m:
                raise ValueError
            a, b, t = m.groups()
        if t not in ('body', 'stdout') or t in edits or not all(
                isinstance(x, str) and re.fullmatch('[a-z ]{1,40}', x) for x in (a,b)):
            raise ValueError
        edits[t] = (a,b)
    if len(edits) != 2:
        raise ValueError
    return edits


def materialize(name, arm, source, edits):
    def edit(t, text):
        a, b = edits[t]
        if arm == 'text':
            return subprocess.check_output(['/usr/bin/sed', f's/{a}/{b}/g'], input=text.encode()).decode()
        if t == 'body':
            return text.replace('b"'+a+'"', 'b"'+b+'"')
        return b + text[len(a):] if text.startswith(a+' ') else text
    return edit('body', source), {x['id']:edit('stdout', bytes.fromhex(x['stdout']).decode()).encode().hex()
                                  for x in g.BASE[name] if x.get('stdout')}


def invoke(q, ref=None):
    cmd = [os.environ['PYTHON_MODEL'], '-IB', str(HERE/'participant.py'), str(MODEL)]
    start = time.monotonic_ns()
    answer = subprocess.check_output(cmd + ([] if ref is None else [ref]), input=q.encode(),
                                     env={'PATH':'/usr/bin:/bin'}, cwd=OUT, timeout=90)
    return dict(json.loads(answer), elapsed_ns=time.monotonic_ns()-start)


def main(mode):
    assert __debug__ and g.sha(SERVER.read_bytes()) == SERVER_HASH and g.sha(MODEL.read_bytes()) == MODEL_HASH
    g.PINS['server_sha256'] = SERVER_HASH  # new build, identical 256 projected source pins
    g.initialize(ROOT, SERVER)
    if mode == 'controls':
        sys.argv = ['gate', '--source', str(ROOT), '--server', str(SERVER), '--scratch', str(OUT),
                    '--output', str(OUT/'controls.jsonl')]
        g.main()
        subprocess.run([sys.executable, '-B', str(g.HERE/'audit_gate.py'), str(OUT/'controls.jsonl')], check=True)
        return
    assert mode in ('fit','dev','held')
    dest = OUT/(mode+'.jsonl')
    assert not dest.exists()
    for name,arm in ORDER:
        if mode != 'fit' and (name == dev) != (mode == 'dev'):
            continue
        start = time.monotonic_ns()
        frames = []
        with g.shell(ROOT, SERVER, OUT, frames) as s:
            p = g.start(s, ROOT, name)
            q = prompt(name, arm, p['source'])
            ref = reference(name, arm) if mode == 'fit' else None
            out = invoke(q, ref)
            row = dict(case=name, arm=arm, prompt=q, **out)
            g.write(dest, row)
            answer = ref if ref else out['result']['text']
            status = 'format'
            try:
                edits = parse(arm, answer)
            except ValueError:
                assert not ref
            else:
                status = 'scope'
                task = g.PROJECTS[name]
                body, obs = materialize(name, arm, p['source'], edits)
                changed = {x['id']:obs[x['id']] for x in g.BASE[name] if x.get('stdout') and obs[x['id']] != x['stdout']}
                if body == p['source'].replace(task['body_old'],task['body_new']) and changed == task['expected_after']:
                    status = 'eligible'
                    if not ref:
                        s.need('inspect_spg', {})
                        packet = g.changes(p, name, body, changed, '2', 'positive')
                        candidate = s.need('apply_change_set', packet)
                        args = dict(**g.scope(candidate), run_process_cases=True)
                        r = s.need('verify_workspace', args)['report']
                        snap = s.need('commit_workspace', args)['snapshot_id']
                        result = dict(candidate_snapshot=snap, preview_ok=r['ok'], preview_status=r['report']['status'],
                                      process_status=r['report']['process_status'], process_cases=len(r['report']['process_cases']),
                                      **s.judge(name, 'changed', snap))
                        row = dict(result=result)
            if ref:
                assert status == 'eligible'
            g.write(dest, dict(case=name, arm=arm, frames=frames, status=status,
                               result=row.get('result') if status=='eligible' and not ref else None,
                               total_ns=time.monotonic_ns()-start))


if __name__ == '__main__':
    main(sys.argv[1])
