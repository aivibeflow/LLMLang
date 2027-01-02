"""Collect a single registered series in an exclusive output file."""
from contextlib import ExitStack
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import shutil
import signal
import sys
from tempfile import TemporaryDirectory
from time import monotonic_ns
import tomllib

from harness import (BROKER, HERE, ROOT, collect, cursors, digest, driver, exchange,
                     launcher, ordinary, peer, policy, static)

PLAN = json.loads((HERE / 'schedule.json').read_bytes())
invoke = ordinary['invoke']


def changed_manifest(root, packages, components):
    target = root / 'changed' / 'action_provider' / '2'
    shutil.copytree(packages['provider'], target)
    manifest = target / 'manifest.json'
    original = json.loads(manifest.read_bytes())
    encode = runpy.run_path(str(HERE.parent / 'REGISTRY-ACTION-BOUNDARIES-01/run.py'))['encode_registry']
    altered = original | dict(language_component_registry_digest=encode(components))
    manifest.write_text(json.dumps(altered))
    return str(target), altered


def attempt(data, root, session, order, phase, arm, layout, alternate):
    view, paths = session
    # Empty only the disposable slot files created by this runner.
    for location in paths.values():
        (location / static['NAME']).unlink(missing_ok=True)
    start = cursors(root)
    try:
        return static['build'](data, session, order, phase, arm, layout)
    finally:
        row = data['rows'][-1]
        row.update(collect(root, start))
        if alternate:
            path, manifest = alternate
            row['manifest'] = manifest
            row['reordered_import'] = view[0].call('import_package', {'path': path}, succeeds=False)


def series(root, data, server):
    packages = static['materialize'](root, data)
    components = tomllib.loads((ROOT / 'language-components.toml').read_text())['components']
    altered = changed_manifest(root, packages, components[::-1])
    with exchange(root, server, data), ExitStack() as stack:
        peers, sessions = {}, {}
        for role, order in PLAN['orders'].items():
            folder = root / role
            exe = launcher(root, folder, server)
            sessions[role] = stack.enter_context(static['launch'](folder, order, packages, exe, BROKER, data))
            peers[role] = peer(folder)
        data['principals'] = peers
        data['drivers'] = {}
        data['setup_ns'] = monotonic_ns() - data['start_ns']
        for phase, role, left, right, _, _ in PLAN['pairs']:
            order = PLAN['orders'][role]
            layout = {k: v for k, v in [('left', left), ('right', right)] if v}
            writers = [peers['second']]
            if phase != 'no-publisher':
                writers.append(peers['writer'])
            readers = [p for k, p in peers.items() if phase != 'no-reader' or k != 'reader']
            current = policy(root, writers, readers)
            alternate = phase == 'registry'
            registry = components[::-1] if alternate else components
            (root / 'registry.toml').write_text('components = ' + json.dumps(registry))
            backend = driver(root, phase == 'tool')
            data['drivers']['alternate' if phase == 'tool' else 'normal'] = backend.read_bytes().hex()
            pair = dict(phase=phase, policy=current, registry=registry)
            data['pairs'].append(pair)
            warm = attempt(data, root, sessions[role], order, phase, 'exchange', layout,
                           altered if alternate else None)
            with static['launch'](root / ('cold-' + phase), order, packages, server, backend, data) as fresh:
                cold = attempt(data, root, fresh, order, phase, 'cold', layout, altered if alternate else None)
                pair['equal'] = {k: Path(warm[k]).read_bytes() == Path(cold[k]).read_bytes()
                                 for k in warm.keys() & cold.keys()}


def timeout(*_):
    raise TimeoutError('600 second series limit')


def main():
    pin, executable, destination = sys.argv[1:]
    server = Path(executable).resolve()
    if not __debug__ or pin != invoke('git', 'rev-parse', 'HEAD') or invoke('git', 'status', '--porcelain'):
        raise SystemExit('require clean published checkout and enabled assertions')
    if digest(server) != PLAN['server_digest']:
        raise SystemExit('wrong pinned server')
    os.environ.pop('LIBRARY_PATH', None)
    data = dict(protocol=pin, start_ns=monotonic_ns(), rows=[], pairs=[], sessions=[], package_files={})
    with Path(destination).open('xb') as out:
        signal.signal(signal.SIGALRM, timeout)
        signal.alarm(600)
        try:
            assert invoke('cc', '-print-file-name=librtprobe.a') == 'librtprobe.a'
            with TemporaryDirectory() as scratch:
                series(Path(scratch), data, server)
        except BaseException as exc:
            data['failure'] = repr(exc)
            raise
        finally:
            signal.alarm(0)
            data['elapsed_ns'] = monotonic_ns() - data['start_ns']
            out.write(gzip.compress(json.dumps(data, sort_keys=True).encode(), mtime=0))


if __name__ == '__main__':
    main()
