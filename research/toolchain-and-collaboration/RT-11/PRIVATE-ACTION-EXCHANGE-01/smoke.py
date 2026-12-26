"""Development only. Author a different unmeasured provider and consumer."""
from contextlib import ExitStack
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from audit import physical
from harness import BROKER, collect, cursors, driver, exchange, launcher, ordinary, peer, policy
from c_import_target import (EDITION, PLAIN, VERSION, apply_request, author_consumer,
                             binding, declaration, make_archive, scope)


def smoke(server, root):
    data = {}
    with exchange(root, server, data), ExitStack() as stack:
        sessions = {}
        for name in ('author', 'consumer'):
            folder = root / name
            exe = launcher(root, folder, server)
            session, *_ = stack.enter_context(ordinary['daemon'](exe, BROKER, folder))
            session.state_dir = folder / 'state'
            sessions[name] = session
        a, b = sessions.values()
        workspace = a.call('create_package', {'name': 'c_provider', 'language_version': EDITION})
        archive = make_archive(root, 'devin', 'int transform(int x){return x+23;}\n')
        edit = a.call('apply_change_set', apply_request(workspace['workspace_id'], 0, 'dev', [
            VERSION, PLAIN, declaration('transform', 'transform', archive),
            *binding('transform', target=True)]))
        dependency = a.call('commit_workspace', scope(edit))
        consumer = author_consumer(a, dependency, 'transform')
        for package in (dependency, consumer):
            b.call('import_package', {'path': package['package_path']})
        for session in sessions.values():
            session.install_archives(archive)
        writer, reader = [peer(root / name) for name in sessions]
        policy(root, [writer], [writer, reader])

        def build(client, expected, alternate=False):
            start = cursors(root)
            result = client.call('build_package', dict(snapshot_id=consumer['snapshot_id'],
                                 target='linux-x86_64', artifact_kind='c_shared', optimize=True))
            events = collect(root, start)
            assert [e['decision'] for e in events['broker']] == expected, events['broker']
            assert len(events['physical']) == int(expected != ['hit'])
            if events['physical']:
                physical(dict(events, root=str(client.state_dir.parent)), alternate)
            return [Path(result[k]).read_bytes() for k in ('artifact', 'header')]
        first = build(a, ['miss', 'stored'])
        assert first == build(b, ['hit'])
        policy(root, [], [reader])
        assert first == build(b, ['revoked'])
        policy(root, [writer], [])
        assert first == build(b, ['deny-read'])
        policy(root, [writer], [reader])
        driver(root, alternate=True)
        build(b, ['miss', 'deny-write'], True)
        driver(root)
        assert first == build(b, ['hit'])
        b.install_archives(make_archive(root, 'devin', 'int transform(int x){return x-15;}\n'))
        assert first != build(b, ['miss', 'deny-write'])
    assert not data['broker_stderr']
    print('MCP private exchange smoke passed')


if __name__ == '__main__':
    with TemporaryDirectory() as tmp:
        smoke(Path(sys.argv[1]).resolve(), Path(tmp))
