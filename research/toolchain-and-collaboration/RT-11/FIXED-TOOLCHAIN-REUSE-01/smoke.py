"""Development only. Different packages, no contract edits or research receipts."""
from pathlib import Path
import os
import subprocess
import shutil
import sys
from tempfile import TemporaryDirectory

from run import HERE, old
from audit import fingerprint
from c_import_target import (EDITION, PLAIN, VERSION, apply_request, author_consumer,
                             binding, declaration, make_archive, scope)


def smoke(server, folder, enabled):
    log = folder / 'log'
    log.touch()
    os.environ.update(RT11_LOG=str(log), RT11_RUSTC=shutil.which('rustc'),
                      LLMLANG_FIXED_TOOLCHAIN_CACHE=str(int(enabled)))
    archive = make_archive(folder, 'devinput', 'int transform(int x){return x+17;}\n')
    with old['daemon'](server, HERE / 'observe.py', folder / 'daemon') as view:
        session, _, timing, _ = view
        session.state_dir = folder / 'daemon/state'
        workspace = session.call('create_package', {'name': 'c_provider', 'language_version': EDITION})
        edit = session.call('apply_change_set', apply_request(workspace['workspace_id'], 0, 'dev', [
            VERSION, PLAIN, declaration('transform', 'transform', archive),
            *binding('transform', target=True)]))
        dependency = session.call('commit_workspace', scope(edit))
        consumer = author_consumer(session, dependency, 'transform')
        session.install_archives(archive)
        request = dict(snapshot_id=consumer['snapshot_id'], target='linux-x86_64', artifact_kind='c_shared')
        observed = {}

        def build(optimize, expected):
            offset = timing.stat().st_size
            start = log.stat().st_size
            result = session.call('build_package', dict(request, optimize=optimize))
            events = old['read_log'](timing, offset)
            steps = [e['step'].split('/')[0] for e in events if e['category'] == 'native-action']
            assert steps == (['key', expected] if enabled else []), steps
            launches = old['read_log'](log, start)
            assert len(launches) == int(not enabled or expected == 'miss')
            if enabled:
                if launches:
                    launch, = launches
                    args = launch['args'][:-3]
                    args[args.index('-L') + 1] = '<stage>'
                    observed[optimize] = (bytes.fromhex(launch['source']).decode(), args,
                                          launch['archives'], launch['compiler'])
                key = fingerprint(str(session.state_dir), observed[optimize])
                assert events[-1]['step'] == expected + '/' + key, events
            artifact = Path(result['artifact'])
            subprocess.run(['readelf', '-h', artifact], check=True, stdout=subprocess.DEVNULL)
            return artifact
        artifact = build(False, 'miss')
        content = artifact.read_bytes()
        mode = artifact.stat().st_mode
        artifact.write_bytes(b'development-corruption')
        restored = build(False, 'hit')
        assert restored.stat().st_mode == mode
        if enabled:
            assert restored.read_bytes() == content
        build(True, 'miss')
        rebuilt = build(False, 'hit')
        if enabled:
            assert rebuilt.read_bytes() == content
        session.install_archives(make_archive(folder, 'devinput', 'int transform(int x){return x-3;}\n'))
        assert build(False, 'miss').read_bytes() != content
        session.install_archives(make_archive(
            folder, 'devinput', 'int transform(int x){return x+17;}\n'))
        # FIFO eviction forces a real recompile in the enabled arm.
        rebuilt = build(False, 'miss')
        if enabled:
            assert rebuilt.read_bytes() == content


if __name__ == '__main__':
    for enabled in (False, True):
        with TemporaryDirectory() as root:
            smoke(Path(sys.argv[1]).resolve(), Path(root), enabled)
            print('MCP smoke passed, cache enabled =', enabled)
