"""Independent schedule, binding, backend-launch and product checks."""
from copy import deepcopy
from hashlib import sha256
import gzip
import json
from pathlib import Path
import re
import runpy
import sys

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / 'schedule.json').read_bytes())
legacy = runpy.run_path(str(HERE.parent / 'PRIMED-ARCHIVE-WITHDRAWAL-01/audit.py'))
response, check_file = legacy['response'], legacy['check_file']
assert PLAN['sources'] == legacy['PLAN']['sources']
assert PLAN['fixture'] == legacy['PLAN']['fixture']


def fingerprint(state, action):
    """Recreate the server key using an independently observed miss."""
    source, args, archives, program = action
    def field(data):
        return len(data).to_bytes(8, 'little') + data
    framed = field(b'linux-cdylib-v1') + field(state.encode()) + field(program.encode())
    framed += len(args).to_bytes(8, 'little')
    framed += b''.join(field(b'' if arg == '<stage>' else arg.encode()) for arg in args)
    framed += field(source.encode())
    name, = archives
    framed += field(name[3:-2].encode()) + field(bytes.fromhex(archives[name]))
    return sha256(framed).hexdigest()


def backend(row, decision, subject):
    events = [e for e in row['timing'] if e['category'] in ('compiler', 'native-action')]
    expected = [] if decision == 'refuse' else [('native-action', 'key')]
    if decision == 'miss':
        expected.append(('compiler', 'rustc'))
    if decision != 'refuse':
        assert events and re.fullmatch(decision + '/[a-f0-9]{64}', events[-1]['step'])
        expected.append(('native-action', events[-1]['step']))
    assert [(e['category'], e['step']) for e in events] == expected
    assert all(e['status'] == 'passed' and 0 < e['elapsed_ns'] <= row['rpc_ns'] for e in events)
    assert len(row['launches']) == int(decision == 'miss')
    if decision == 'miss':
        launch, = row['launches']
        source = bytes.fromhex(launch['source']).decode()
        for symbol in (subject['caller'], subject['ids']['supply']):
            assert 'llmlang_source_' + symbol in source
        args = launch['args'][:]
        assert args[-3] == '-o' and args[-1] == 'package.rs'
        assert args[args.index('--crate-type') + 1] == 'cdylib'
        assert args[args.index('--target') + 1] == 'x86_64-unknown-linux-gnu'
        assert 'opt-level=3' in args
        assert args[args.index('-L') + 1] == launch['cwd']
        args[args.index('-L') + 1] = '<stage>'
        name, = launch['archives']
        assert 'static=' + name[3:-2] in args and bytes.fromhex(launch['archives'][name]).startswith(b'!<arch>')
        return (source, args[:-3], launch['archives'], launch['compiler'])


def check(data, pin):
    assert data['protocol'] == pin and 'failure' not in data
    assert 0 < data['setup_ns'] < data['total_ns'] <= 300_000_000_000
    subjects = data['authored']
    assert set(subjects) == {'1', '2'}
    for version, subject in subjects.items():
        legacy['subject_check'](subject, version)
    a, b = subjects['1'], subjects['2']
    assert a['caller'] != b['caller'] and a['interface'] == b['interface']
    assert {k for k, v in a['ids'].items() if b['ids'][k] != v} == {'required'}
    rows = data['rows']
    assert len(rows) == 16 and len(set(r['state'] for r in rows)) == 9
    assert set(data['comparisons']) == {p['phase'] for p in PLAN['pairs']}
    archives, actions, deliveries, costs = {}, {}, {}, []
    for i, row in enumerate(rows):
        pair = PLAN['pairs'][i // 2]
        phase, version, label = (pair[k] for k in ('phase', 'version', 'input'))
        warm = i % 2 == 0
        role = 'warm' if warm else 'fresh'
        assert (row['phase'], row['role']) == (phase, role)
        subject = subjects[version]
        request = legacy['FIXTURE']['build'] | {'snapshot_id': subject['consumer']['snapshot_id']}
        assert row['request'] == request
        imports = ('provider', 'consumer') if not warm or i < 4 else ()
        for kind, (arg, result) in zip(imports, row['imports'], strict=True):
            assert arg == {'path': subject[kind]['package_path']}
            assert result['snapshot_id'] == subject[kind]['snapshot_id']
        before, after = row['before'], row['after']
        assert (row['state'] == rows[0]['state']) == warm
        assert before['products'] == (rows[i-2]['after']['products'] if warm and i else {})
        archive = before['archive']
        assert archive == after['archive']
        if label:
            digest = check_file(archive, str(Path(row['state']) / PLAN['installed']))
            assert 'hex' in archive and archives.setdefault(label, digest) == digest
            if warm and pair['warm'] == 'retain':
                assert row['archive_ns'] is None and archive == rows[i-2]['after']['archive']
            else:
                assert row['archive_ns'] > 0 and row['source'] == PLAN['sources'][label]
                assert check_file(row['prepared']) == digest
        else:
            assert archive is None and row['archive_ns'] is None
        assert not row['proof'] and 0 < row['rpc_ns'] <= 90_000_000_000
        decision = ('refuse' if not label else 'hit' if i in (4, 6, 8, 14) else 'miss')
        action = backend(row, decision, subject)
        result = response(row)
        assert bool(row['raw'].get('isError')) == (not label)
        assert row['verdict'] == ('delivered' if label else 'refused')
        assert data['comparisons'][phase] == (dict(artifact=True, header=True) if label else {})
        if label:
            key = version, label
            if action:
                assert actions.setdefault(key, action) == action
            else:
                assert key in actions
            step, = [e['step'] for e in row['timing'] if e['category'] == 'native-action' and '/' in e['step']]
            assert step == decision + '/' + fingerprint(row['state'], actions[key])
            assert result['verification_status'] == 'unchecked'
            assert result['snapshot_id'] == request['snapshot_id'] and result['target'] == request['target']
            assert list(result['native_imports'].values()) == [
                dict(abi='linux-x86_64-sysv', library='rtprobe', linkage='static_archive', symbol='transform')]
            product = {}
            for kind in ('artifact', 'header'):
                path = result[kind]
                assert Path(path).parent == Path(row['state']) / 'artifacts'
                info = after['products'][path]
                assert 'hex' in info or kind == 'artifact'
                product[kind] = check_file(info, path)
            assert deliveries.setdefault(key, product) == product
            probe_path = result['artifact']
        else:
            assert result == dict(code='BuildFailed', message='missing C import archive librtprobe.a for linux-x86_64')
            assert before['products'] == after['products']
            probe_path = response(rows[8])['artifact'] if warm else None
        if probe_path:
            probe, = row['probes']
            assert probe['path'] == probe_path and probe['exit'] == 0 and not probe['stderr']
            assert json.loads(probe['stdout']) == [41, 16 if label == 'B' else 8]
        else:
            assert not row['probes']
        costs.append(dict(phase=phase, role=role, decision=decision, launches=len(row['launches']),
                          archive_ns=row['archive_ns'], rpc_ns=row['rpc_ns'],
                          stages_ns={e['step']: e['elapsed_ns'] for e in row['timing']
                                     if e['category'] in ('compiler', 'native-action')}))
    assert archives['A'] != archives['B']
    assert actions['1', 'A'][0] != actions['2', 'A'][0]
    assert actions['1', 'A'][2] == actions['2', 'A'][2]
    assert actions['2', 'A'][:2] == actions['2', 'B'][:2]
    assert actions['2', 'A'][2] != actions['2', 'B'][2]
    assert deliveries['2', 'A']['artifact'] != deliveries['2', 'B']['artifact']
    assert data['setup_ns'] + sum((c['archive_ns'] or 0) + c['rpc_ns'] for c in costs) <= data['total_ns']
    return costs


def controls(data, pin):
    for index, key, other in [(2, 'request', 0), (4, 'launches', 5), (2, 'timing', 4),
                              (10, 'raw', 8), (12, 'probes', 8), (14, 'after', 8)]:
        altered = deepcopy(data)
        altered['rows'][index][key] = data['rows'][other][key]
        try:
            check(altered, pin)
        except AssertionError:
            continue
        raise ValueError(f'accepted mutation {index} {key}')


if __name__ == '__main__':
    if not __debug__:
        raise SystemExit('enable Python assertions')
    pin, first, replay = sys.argv[1:]
    assert re.fullmatch('[0-9a-f]{40}', pin)
    inputs = []
    for path in (first, replay):
        with gzip.open(path) as stream:
            data = json.load(stream)
        costs = check(data, pin)
        controls(data, pin)
        inputs.append(data)
        print(json.dumps(costs))
    assert inputs[0]['tools'] == inputs[1]['tools']
    assert inputs[0]['rows'][0]['state'] != inputs[1]['rows'][0]['state']
