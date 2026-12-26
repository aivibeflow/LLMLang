"""Rebuild exchange decisions from physical cold witnesses, without importing the runner or launcher."""
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import sys
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / 'schedule.json').read_bytes())
STATIC = json.loads((HERE / PLAN['source']).read_bytes())
OLD = runpy.run_path(str(HERE.parent / 'STATIC-SEARCH-ORDER-01/audit.py'))
COMPONENTS = tomllib.loads((ROOT / 'language-components.toml').read_text())['components']
BROKER = ROOT / 'draft/build/server/native_action_exchange.py'


def digest(data):
    return sha256(data).hexdigest()


def encode(record):
    return digest(json.dumps(record, separators=(',', ':'), sort_keys=True).encode())


def registry(order):
    return digest(b'LLMLANG\0language-component-registry\0' + b''.join(
        len(v.encode()).to_bytes(4, 'big') + v.encode() for v in order))


def packages(data):
    raw = (HERE.parent / 'PRIMED-ARCHIVE-WITHDRAWAL-01/first.json.gz').read_bytes()
    assert digest(raw) == STATIC['packages_sha256']
    fixture = json.loads(gzip.decompress(raw))['authored']['2']
    for role in ('provider', 'consumer'):
        files = fixture[role + '_files']
        assert data['package_files'][role] == {k: digest(bytes.fromhex(v)) for k, v in files.items()}
        manifest = json.loads(bytes.fromhex(files['manifest.json']))
        assert manifest['language_component_registry_digest'] == registry(COMPONENTS)
        if role == 'provider':
            provider = manifest
    sessions = {v['root']: v for v in data['sessions']}
    assert len(sessions) == len(data['sessions']) == 4 + len(PLAN['pairs'])
    for session in sessions.values():
        for role, (actual, path, result) in zip(('provider', 'consumer'), session['imports'], strict=True):
            assert actual == role and path == str(Path(data['root']) / ('action_' + role) / '2')
            assert result['snapshot_id'] == fixture[role]['snapshot_id']
    return sessions, provider


def physical(row, alternate):
    call, = row['physical']
    assert call['flags'] == (['-C', 'codegen-units=1'] if alternate else [])
    argv = call['argv'][:]
    assert argv[-3:] == ['-o', argv[-2], 'package.rs']
    assert Path(argv[-2]).is_relative_to(Path(row['root']) / 'state/artifacts')
    assert argv[argv.index('-L') + 1] == call['cwd']
    assert Path(call['cwd']).parent == Path(row['root']) / 'temp'
    argv[argv.index('-L') + 1] = '<stage>'
    argv[-2] = '<output>'
    name, = call['archives']
    assert name == 'lib' + argv[argv.index('-l') + 1].removeprefix('static=') + '.a'
    assert argv[argv.index('--crate-type') + 1] == 'cdylib' and 'opt-level=3' in argv
    return dict(argv=argv, libraries={name: digest(bytes.fromhex(call['archives'][name]))},
                source=digest(bytes.fromhex(call['source'])))


def delivered(row, label, slots, symbols):
    assert row['request'] == STATIC['request'] and row['before'] == row['after']
    assert not row['proof'] and 0 < row['rpc_ns'] <= 90_000_000_000 and row['provision_ns'] > 0
    assert row['before']['local'] is None
    assert set(row['direct']) == {s for s, v in slots.items() if v and v != 'invalid'}
    for slot, value in slots.items():
        info = row['before'][slot]
        if not value:
            assert info is None
            continue
        path = Path(row['root']) / slot / 'librtprobe.a'
        checksum = OLD['file_hash'](info, path)
        assert symbols.setdefault(value, checksum) == checksum
        if value == 'invalid':
            assert bytes.fromhex(info['hex']) == STATIC['invalid'].encode()
        else:
            direct = row['direct'][slot]
            assert direct['source'] == STATIC['sources'][value] and direct['file'] == info
            assert direct['result'] == str(OLD['VALUES'][value])
    if label:
        return OLD['delivered'](row, label)
    assert not row['physical'] and not row['broker'] and not row['events']
    if slots['left']:
        return OLD['delivered'](row, 'X')
    assert row['raw']['isError'] and row['verdict'] == 'refusal' and 'probe' not in row
    result = row['raw'].get('structuredContent') or json.loads(row['raw']['content'][0]['text'])
    assert result == dict(code='BuildFailed', message='missing C import archive librtprobe.a for linux-x86_64')
    assert not any(e['category'] == 'compiler' for e in row['timing'])
    return ('refused',)


def check(data, pin):
    assert data['protocol'] == pin and not data['broker_stderr'] and 'failure' not in data
    assert 0 < data['setup_ns'] < data['elapsed_ns'] <= 600_000_000_000
    tools = data['tools']
    assert tools[data['server']]['sha256'] == PLAN['server_digest']
    launcher, = [v['sha256'] for k, v in tools.items() if k.endswith('/native_action_exchange.py')]
    assert launcher == digest(BROKER.read_bytes())
    assert data['system'] == data['system_after'] and len(data['system']) > 20
    assert data['tool_hashes_after'] == {k: v['sha256'] for k, v in tools.items()}
    assert data['image'] == digest(json.dumps([tools, data['system']], sort_keys=True).encode())
    peers = data['principals']
    assert set(peers) == set(PLAN['orders']) and len(set(peers.values())) == 4
    assert all(re.fullmatch('[0-9a-f]{64}', p) for p in peers.values())
    sessions, provider = packages(data)
    rows = data['rows']
    assert len(rows) == 2 * len(PLAN['pairs'])
    cache, symbols, traces, actions, costs = {}, {}, {}, {}, []
    representations = {}
    for i, (spec, pair) in enumerate(zip(PLAN['pairs'], data['pairs'], strict=True)):
        phase, role, left, right, label, expected = spec
        slots = dict(left=left, right=right)
        order = PLAN['orders'][role]
        assert pair['phase'] == phase
        selected = next((slots[s] for s in order if slots[s]), None)
        assert label == (None if selected == 'invalid' else selected)
        publishers = [peers['second']] + ([] if phase == 'no-publisher' else [peers['writer']])
        readers = {p for k, p in peers.items() if phase != 'no-reader' or k != 'reader'}
        assert pair['policy']['publishers'] == publishers and set(pair['policy']['readers']) == readers
        assert pair['registry'] == (COMPONENTS[::-1] if phase == 'registry' else COMPONENTS)
        remote, cold = rows[2*i:2*i+2]
        for row, arm, path in ((remote, 'exchange', role), (cold, 'cold', 'cold-' + phase)):
            assert (row['phase'], row['role'], row['order']) == (phase, arm, order)
            assert row['root'] == str(Path(data['root']) / path)
            assert sessions[row['root']]['search'] == ':'.join(str(Path(row['root']) / s) for s in order)
            if phase == 'registry':
                assert row['manifest'] == provider | dict(language_component_registry_digest=registry(COMPONENTS[::-1]))
                assert row['reordered_import']['code'] == 'ValidationFailed'
                assert 'unknown language component registry digest' in row['reordered_import']['message']
            costs.append([phase, arm, row['provision_ns'], row['rpc_ns'], len(row['physical'])])
        assert not cold['broker'] and not cold['events']
        actual = delivered(remote, label, slots, symbols)
        assert actual == delivered(cold, label, slots, symbols)
        assert pair['equal'] == (dict(artifact=True, header=True) if label else {})
        if not label:
            continue
        alternate = phase == 'tool'
        witness = physical(cold, alternate)
        assert traces.setdefault(label, witness) == witness
        driver = bytes.fromhex(data['drivers']['alternate' if alternate else 'normal'])
        assert driver.endswith((HERE / 'compiler.py').read_bytes())
        action = dict(schema='linux-cdylib-v1', registry=pair['registry'], image=data['image'],
                      env={'LC_ALL': 'C', 'PATH': data['path']}, server=PLAN['server_digest'],
                      launcher=launcher, compiler=digest(driver), program=str(Path(data['root']) / 'driver'),
                      **witness)
        key = encode(action)
        actions[phase] = key
        # Compare equality partitions, never the numerical values of unlike encodings.
        parts = []
        for field, value in sorted(action.items()):
            for blob in (field.encode(), json.dumps(value, sort_keys=True).encode()):
                parts.append(len(blob).to_bytes(8, 'big') + blob)
        representations[phase] = dict(
            exact=key, framed=digest(b''.join(parts)), request=encode(remote['request']),
            unordered=encode({k: remote['before'][k]['sha256'] for k in slots}),
            whole=encode([order, {k: remote['before'][k]['sha256'] for k in slots},
                          action['registry'], action['compiler']]),
            unversioned=encode({k: v for k, v in action.items() if k != 'compiler'}))
        event, = remote['events']
        assert event['action'] == action and event['key'] == key
        assert [v['decision'] for v in remote['broker']] == expected
        for item in remote['broker']:
            assert item['who'] == peers[role] and item['key'] == key
        if not expected:
            assert event['decision'] == 'registry-denied' and phase == 'registry'
        else:
            assert {k: event[k] for k in remote['broker'][0]} == remote['broker'][0]
        if len(expected) == 2:
            assert event['publication'] == remote['broker'][1]
            assert key not in cache
            if expected[1] == 'stored':
                assert peers[role] in publishers
                cache[key] = (peers[role], actual[0])
            else:
                assert peers[role] not in publishers
        if expected == ['hit']:
            assert not remote['physical'] and event['who'] in readers
            assert event['producer'] in publishers and event['producer'] != event['who']
            assert cache[key] == (event['producer'], event['digest']) and event['digest'] == actual[0]
        else:
            assert physical(remote, alternate) == witness
            if expected == ['deny-read']:
                assert key in cache and peers[role] not in readers
            if expected == ['revoked']:
                assert cache[key][0] not in publishers and peers[role] in readers
    assert len(set(symbols.values())) == 5
    assert actions['prime'] == actions['unused'] == actions['recover']
    assert len({actions[p] for p in ('prime', 'selected', 'reverse', 'tool', 'registry')}) == 5
    assert len(cache) == 2 and len({x[1] for x in cache.values()}) == 2
    from itertools import combinations
    differences = {}
    for column in representations['prime']:
        pairs = [(x['exact'] == y['exact'], x[column] == y[column])
                 for x, y in combinations(representations.values(), 2)]
        differences[column] = dict(pairs=len(pairs), aliases=pairs.count((False, True)),
                                   splits=pairs.count((True, False)))
    assert differences['framed'] == dict(pairs=78, aliases=0, splits=0)
    assert differences['request']['aliases'] and differences['unordered']['aliases']
    assert differences['whole']['splits'] and differences['unversioned']['aliases']
    return dict(costs=costs, keys=actions, encodings=differences, elapsed_ns=data['elapsed_ns'])


def mutations(data, pin):
    # Change only one observation per trial. Preserve the producer's other claims.
    for index, field, other in [(2, 'physical', 3), (2, 'broker', 0), (6, 'before', 2),
                                (10, 'order', 2), (16, 'events', 2), (18, 'broker', 2),
                                (20, 'manifest', None), (22, 'events', 2), (24, 'raw', 2),
                                (26, 'verdict', 2), (28, 'probe', 10), (28, 'products', 10),
                                (None, 'drop', None), (None, 'duplicate', None)]:
        changed = deepcopy(data)
        rows = changed['rows']
        if field == 'drop':
            rows.pop()
        elif field == 'duplicate':
            rows[2] = rows[0]
        else:
            rows[index][field] = rows[other][field] if other is not None else {}
        try:
            check(changed, pin)
        except (AssertionError, KeyError, ValueError):
            continue
        raise ValueError('accepted mutation ' + field)


if __name__ == '__main__':
    if not __debug__:
        raise SystemExit('enable assertions')
    pin, first, replay = sys.argv[1:]
    assert re.fullmatch('[0-9a-f]{40}', pin)
    captures = []
    for path in (first, replay):
        with gzip.open(path) as stream:
            data = json.load(stream)
        result = check(data, pin)
        mutations(data, pin)
        print(json.dumps(result, sort_keys=True))
        captures.append(data)
    a, b = captures
    assert a['tools'] == b['tools'] and a['root'] != b['root']
    assert set(a['principals'].values()).isdisjoint(b['principals'].values())
