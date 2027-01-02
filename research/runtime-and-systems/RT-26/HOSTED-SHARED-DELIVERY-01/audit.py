"""Derive the expected ledger independently from the roster and pipe observations."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / 'plan.json').read_bytes())


def check_inputs(data, pin):
    assert re.fullmatch('[0-9a-f]{40}', pin) and data['pin'] == pin and 'failure' not in data
    def git(*args):
        return subprocess.check_output(['git', *args], cwd=ROOT)
    assert git('rev-parse', pin + '^{tree}').decode().strip() == data['tree']
    folder = HERE.relative_to(ROOT)
    paths = [folder / name for name in ('plan.json', 'observe.c', 'client.rs', 'run.py', 'audit.py')]
    paths.extend(Path('draft/build/read-executor') / name for name in ('Cargo.toml', 'Cargo.lock'))
    paths.extend(Path('draft/src/server') / (name + '.rs') for name in
                 ('native_local_tasks', 'read_quota', 'mediated_read', 'read_executor'))
    assert data['inputs'] == {str(p): sha256(git('show', f'{pin}:{p}')).hexdigest() for p in paths}
    for file in ('plan.json', 'audit.py'):
        assert sha256((HERE / file).read_bytes()).hexdigest() == data['inputs'][str(folder / file)]
    assert data['artifacts'] == data['after'] and len(set(data['artifacts'].values())) == 4
    commands = data['commands']
    assert len(commands) == 12 and all(c['exit'] == 0 and c['elapsed_ns'] > 0 for c in commands)
    assert [c['stdout'].strip() for c in commands[:3]] == [pin, '', data['tree']]
    assert set(data['tools']) == {'rustc', 'cargo', 'python3', 'cc', 'ld'}
    for name in ('rustc', 'cargo'):
        assert data['tools'][name]['version'].startswith(name + ' 1.85.1 ')
    cargo, cc, plain, observed = [c['argv'] for c in commands[-4:]]
    assert cargo[:7] == ['cargo', 'build', '--locked', '--offline', '--release',
                          '--manifest-path', 'draft/build/read-executor/Cargo.toml']
    assert cc[0] == 'cc' and cc[-3].endswith('/observe.c')
    assert plain[:3] == ['rustc', '--edition=2021', '-O'] and plain[3].endswith('/client.rs')
    assert plain[:7] == observed[:7] and plain[4] == '--extern' and plain[6] == '-o'
    assert plain[5] == 'llmlang_read_executor=' + cargo[-1] + '/release/libllmlang_read_executor.rlib'
    assert plain[5].split('=', 1)[1] in data['artifacts'] and cc[-1] in data['artifacts']
    assert plain[7].endswith('/plain') and len(plain) == 8
    assert observed[7].endswith('/observed') and observed[8:] == [
        '--cfg', 'observe_calls', '-C', 'link-arg=' + cc[-1], '-C', 'link-arg=-Wl,--wrap=read']
    assert data['setup_ns'] >= sum(c['elapsed_ns'] for c in commands)
    return {'plain': plain[7], 'observed': observed[7]}


def dispatch(text, prefix):
    assert text.startswith(prefix) and text.endswith(')')
    match = re.fullmatch(r'Dispatch \{ source: ThreadId\((\d+)\), destination: ThreadId\((\d+)\), provider: ThreadId\((\d+)\) \}', text[len(prefix):-1])
    assert match and len(set(match.groups())) == 3
    return match.groups()[:2]


def trial(row):
    mode, arm = row['case']
    cancel = arm != 'normal'
    discard = arm == 'discard'
    assert row['exit'] == 0 and not row['stderr'] and row['prefill'] == 3
    assert len(set(row['pipes'])) == 2 and row['argv'][1] != row['argv'][2]
    assert row['argv'][3] == arm and row['elapsed_ns'] > 0
    order = ['begin', 'entered', 'early', 'ack', 'release', 'terminal', 'ready', 'foreign']
    order += ['discard'] if discard else ['take', 'replay']
    order += ['peer', 'mismatch', 'final', 'again']
    held = spent = delivered = 0
    expected = {
        'begin': '(0, 1)', 'early': 'Err(Capacity)', 'release': 'Err(Capacity)', 'ready': 'Err(Capacity)',
        'ack': '(Some((true, false)), true, None)' if cancel else '(None, true, None)',
        'terminal': 'Some(true)' if cancel else 'Some(false)',
        'foreign': 'Err(ForeignReceipt)', 'discard': '()', 'mismatch': 'Err(ForeignReceipt)',
        'take': 'Ok(Ok([79, 75]))', 'final': 'Ok(Ok([66, 67, 68]))',
        'again': 'Err(AlreadyTaken)', 'replay': 'Err(AlreadyTaken)'}
    sibling_started = False
    threads = {}
    signature = []
    for phase, event in zip(order, row['events'], strict=True):
        name, h, s, free, ops, value, trace = event['raw'].split('|')
        assert name == phase
        if phase == 'entered':
            held = 3
            placement = dispatch(value, '((0, 1), ')
        elif phase == 'peer':
            assert held == 0 and 5 - spent >= 3
            held = 3
            sibling_started = True
            assert dispatch(value, '((1, 5), Some(false), ') == placement
        else:
            assert value == expected[phase]
        if phase in ('early', 'release', 'ready'):
            assert 5 - spent - held < 3
        if phase in ('take', 'discard', 'final'):
            assert held == 3
            held = 0
            if phase != 'discard':
                spent += 2 if phase == 'take' else 3
                delivered += 1
        assert tuple(map(int, [h, s, free, ops])) == (held, spent, 5 - held - spent, delivered)
        assert event['queued'] == [0, 0 if sibling_started else 3]
        assert event.get('write') == (2 if phase == 'release' else None)
        counters = json.loads(trace)
        if mode == 'observed':
            assert len(counters) == 10
            for i, started, completed, size in (
                    (0, phase != 'begin', order.index(phase) >= order.index('terminal'), 2),
                    (1, sibling_started, sibling_started, 3)):
                section = counters[5*i:5*i+5]
                if started:
                    tid = section[2]
                    assert tid > 0 and tid != row['pid'] and threads.setdefault(i, tid) == tid
                    assert section == [1, 3, tid, int(completed), size if completed else 0]
                else:
                    assert section == [0]*5
        else:
            assert counters == []
        signature.append([phase, held, spent, delivered])
    return signature


def matrix(data, binaries):
    roster = [(i, case) for i, cases in enumerate(PLAN['rounds']) for case in cases]
    assert len(roster) == 12
    assert (PLAN['ceiling'], PLAN['maximum'], PLAN['owner'], PLAN['sibling']) == (5, 3, 'OK', 'BCD')
    groups = {}
    for (index, case), row in zip(roster, data['rows'], strict=True):
        assert row['round'] == index and row['case'] == case
        assert row['argv'][0] == binaries[case[0]] and row['argv'][0] in data['artifacts']
        signature = trial(row)
        assert groups.setdefault(case[1], signature) == signature
    assert groups['normal'] == groups['cancel'] and groups['discard'][-1][2:] == [3, 1]
    assert data['setup_ns'] + sum(r['elapsed_ns'] for r in data['rows']) <= data['elapsed_ns']
    return groups


def controls(data, binaries):
    for kind in ('drop', 'duplicate', 'order', 'case', 'observer', 'refund', 'capacity', 'stale',
                 'terminal', 'peer', 'double', 'discard', 'extra-read', 'queue', 'release', 'migration'):
        altered = deepcopy(data)
        rows = altered['rows']
        events = rows[1]['events']
        def swap(index, field, value):
            parts = events[index]['raw'].split('|')
            parts[field] = value
            events[index]['raw'] = '|'.join(parts)
        if kind == 'drop':
            rows.pop()
        elif kind == 'duplicate':
            rows[1] = rows[0]
        elif kind == 'order':
            events[2], events[3] = events[3], events[2]
        elif kind == 'case':
            rows[0]['case'][1] = 'normal'
        elif kind == 'observer':
            swap(1, 6, '[]')
        elif kind == 'refund':
            swap(3, 1, '0')
        elif kind == 'capacity':
            swap(4, 5, 'Ok((1, 3))')
        elif kind == 'stale':
            swap(7, 5, 'Ok(Ok([]))')
        elif kind == 'terminal':
            swap(5, 5, 'Some(false)')
        elif kind == 'peer':
            swap(-3, 5, 'Ok(Ok([79, 75]))')
        elif kind == 'double':
            swap(9, 2, '4')
        elif kind == 'discard':
            events = rows[5]['events']
            swap(8, 2, '2')
        elif kind == 'extra-read':
            swap(6, 6, '[2,3,1,2,2,0,0,0,0,0]')
        elif kind == 'queue':
            events[2]['queued'][1] = 0
        elif kind == 'release':
            events[4]['write'] = 1
        else:
            swap(1, 5, '((0, 1), Dispatch { source: ThreadId(1), destination: ThreadId(1), provider: ThreadId(3) })')
        try:
            matrix(altered, binaries)
        except (AssertionError, ValueError):
            continue
        raise ValueError('accepted ' + kind)


if __name__ == '__main__':
    if not __debug__:
        raise SystemExit('enable assertions')
    pin, raw = sys.argv[1:]
    data = json.loads(Path(raw).read_bytes())
    binaries = check_inputs(data, pin)
    groups = matrix(data, binaries)
    controls(data, binaries)
    print(json.dumps(dict(pin=pin, signatures=groups, mutations_rejected=16,
                          elapsed_ns=data['elapsed_ns'], trial_ns=[r['elapsed_ns'] for r in data['rows']])))
