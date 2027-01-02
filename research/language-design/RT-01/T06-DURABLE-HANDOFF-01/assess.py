"""Independent event reader. No runner, server libraries or prior verdicts."""
from hashlib import sha256
import json
from pathlib import Path
import sys
import tarfile

HERE = Path(__file__).resolve().parent


def check(file, registered):
    lines = iter(map(json.loads, file.read_text().splitlines()))
    assert next(lines) == dict(
        registered=registered, inputs=sha256((HERE/'inputs.sha256').read_bytes()).hexdigest(),
        server='ddcc7bccf4073aeea1931af1a08dff216fc774e1ef4ce1493758e62a4d5e16df')
    assert sha256((HERE/'starter.tar.gz').read_bytes()).hexdigest() == (
        '1157675b945d8ca7a839f55deb2262d798badd39d4cf84439b6e7286f32bab1b')
    with tarfile.open(HERE/'starter.tar.gz') as archive:
        data = {f.name: json.load(archive.extractfile(f)) for f in archive
                if f.name.endswith(('/package.json', '/functions.json', '/interfaces.json'))}
    results = []
    for version in (['93', '51', '74'] if registered else [None]):
        consumers = ['checkout', 'receipt'] if registered else ['receipt']
        phase = 'stage'
        pid = next(lines)
        assert pid == dict(version=version, phase=phase, pid=pid['pid']) and pid['pid'] > 0

        def event(name, tool):
            row = next(lines)
            assert (row['phase'], row['version'], row['label'], row['tool']) == (phase, version, name, tool)
            assert row['elapsed_ns'] > 0
            return row['args'], row['reply']

        def error(reply):
            assert reply['isError']
            return json.loads(reply['content'][0]['text'])

        def success(reply):
            assert not reply['isError']
            return reply['structuredContent']

        def path_for(name):
            return 'starter/' + ('offers/' if name == version else 'base/') + name

        def load(name, table):
            return data[path_for(name)+'/'+table+'.json']

        for name in consumers:
            args, raw = event(name, 'import_package')
            assert args['path'].endswith('/'+path_for(name))
            assert error(raw) == dict(code='MissingDependency', message='unavailable pricing at 1')
        packages = ['pricing', *consumers] + ([version] if registered else [])
        initial, functions = {}, {}
        for name in packages:
            args, raw = event(name, 'import_package')
            assert args['path'].endswith('/'+path_for(name))
            frozen = load(name, 'package')
            assert success(raw)['snapshot_id'] == frozen['snapshot_id']
            assert success(raw)['version'] == frozen['selection']['version']
            args, raw = event(name, 'open_workspace')
            assert args == {'snapshot_id': frozen['snapshot_id']}
            w = initial[name] = success(raw)
            assert w['revision'] == 0 and w['base_snapshot'] == frozen['snapshot_id']
            assert w['package'] == frozen['name']
            assert w['manifest']['dependencies'] == ({'pricing': '1'} if name in consumers else {})
            functions[name], = load(name, 'functions')
            export, = w['exports']
            assert export['impl_hash'] == functions[name]['implHash']
            assert export['interface_hash'] == load(name, 'interfaces')[0]['interfaceHash']
        assert len({w['workspace_id'] for w in initial.values()}) == len(packages)

        def verify(name, rev, target):
            args, raw = event(name, 'verify_workspace')
            assert args == dict(expected_revision=rev, workspace_id=initial[name]['workspace_id'])
            proof = success(raw)
            assert proof['workspace_id'] == args['workspace_id'] and proof['revision'] == rev
            report = proof['report']['report']
            expected = [] if name not in consumers else [dict(
                caller_impl_hash=functions[name]['implHash'],
                callee_impl_hash=functions[target]['implHash'],
                required_contract_hash=functions[target]['providedContractHash'])]
            assert report['calls'] == expected, (name, target, report['calls'], expected)
            return report['status']

        for name in packages:
            assert verify(name, 0, 'pricing') == 'VERIFIED'
        decisions = {}
        for name in consumers:
            args, raw = event(name, 'apply_change_set')
            assert args == dict(expected_revision=0, workspace_id=initial[name]['workspace_id'],
                                idempotency_key='select', operations=[dict(
                                    op='pin_dependency', name='pricing', version=version or '1',
                                    expected_version='1' if registered else '999')])
            if raw['isError']:
                refused = error(raw)
                assert refused['code'] == ('ValidationFailed' if registered else 'Conflict'), refused
                decisions[name] = (0, refused)
            else:
                changed = success(raw)
                assert registered and changed['revision'] == 1
                assert changed['workspace_id'] == initial[name]['workspace_id']
                decisions[name] = (1, None)
        before = {}
        for phase in ['stage', 'restart']:
            if phase == 'restart':
                new = next(lines)
                assert new == dict(phase=phase, version=version, pid=new['pid'])
                assert new['pid'] > 0 and new['pid'] != pid['pid']
            for name in consumers:
                rev, refusal = decisions[name]
                args, raw = event(name, 'resources/read')
                w = initial[name]
                assert args == dict(uri=w['resource_uri'])
                item, = raw['contents']
                assert item['uri'] == args['uri']
                current = json.loads(item['text'])
                for key in ('workspace_id', 'exports', 'package', 'base_snapshot', 'version'):
                    assert current[key] == w[key]
                assert current['revision'] == rev
                assert current['manifest']['dependencies'] == {'pricing': version if rev else '1'}
                status = verify(name, rev, version if rev else 'pricing')
                if not rev:
                    assert status == 'VERIFIED'
                if phase == 'stage':
                    before[name] = current, status
                else:
                    assert before[name] == (current, status)
                    results.append(dict(offer=version, consumer=name, refusal=refusal,
                                        retained_status=status, selected=bool(rev),
                                        matches=bool(rev and status == 'VERIFIED') == (version == '74')))
    assert next(lines, None) is None
    return dict(registered=registered, events_sha256=sha256(file.read_bytes()).hexdigest(),
                rows=results, compatible_only=all(row['matches'] for row in results) if registered else None)


if __name__ == '__main__':
    if not __debug__ or len(sys.argv) != 3 or sys.argv[1] not in ('dev', 'registered'):
        raise SystemExit('usage: assess.py dev|registered output-directory')
    print(json.dumps(check(Path(sys.argv[2])/'events.jsonl', sys.argv[1] == 'registered'), indent=2))
