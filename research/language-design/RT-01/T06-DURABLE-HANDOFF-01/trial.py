"""Public T06 selection-only handoff. Development uses no offers."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import tarfile
import tempfile
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / 'draft/build/server/tests'))
from mcp_e2e import SUITE_DAEMONS, apply_request, scope, server, shutdown_suite_daemons


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def record(out, **fields):
    with (out/'events.jsonl').open('a') as stream:
        print(json.dumps(fields, sort_keys=True), file=stream)


def arm(binary, out, version, scratch):
    state = scratch/'store'
    with tarfile.open(HERE/'starter.tar.gz') as archive:
        archive.extractall(scratch, filter='data')
    base = scratch/'starter/base'
    clients = ('checkout', 'receipt') if version else ('receipt',)
    work = {}
    uris = {}
    for phase in ('stage', 'restart'):
        try:
            with server(binary, state, state_store='json', timeout=160) as session:
                pid = SUITE_DAEMONS[str(state.resolve())]['pid']
                record(out, version=version, phase=phase, pid=pid)

                def call(label, tool, args):
                    start = time.monotonic_ns()
                    raw = session.client.call_tool(tool, args)
                    record(out, version=version, phase=phase, label=label, tool=tool,
                           args=args, reply=raw, elapsed_ns=time.monotonic_ns()-start)
                    return None if raw.get('isError') else raw['structuredContent']

                if phase == 'stage':
                    for name in clients:
                        call(name, 'import_package', {'path': str(base/name)})
                    for name in ('pricing', *clients, *((version,) if version else ())):
                        path = base/name if name != version else scratch/'starter/offers'/name
                        published = call(name, 'import_package', {'path': str(path)})
                        work[name] = call(name, 'open_workspace', {'snapshot_id': published['snapshot_id']})
                    uris = {k: w["resource_uri"] for k, w in work.items()}
                    for name, row in work.items():
                        call(name, 'verify_workspace', scope(row))
                    for name in clients:
                        row = work[name]
                        op = dict(op='pin_dependency', name='pricing', version=version or '1',
                                  expected_version='1' if version else '999')
                        change = apply_request(row['workspace_id'], row['revision'], 'select', [op])
                        edited = call(name, 'apply_change_set', change)
                        if edited:
                            work[name] = edited
                for name in clients:
                    start = time.monotonic_ns()
                    raw = session.request('resources/read', uri=uris[name])
                    record(out, version=version, phase=phase, label=name, tool='resources/read',
                           args={'uri': uris[name]}, reply=raw, elapsed_ns=time.monotonic_ns()-start)
                    call(name, 'verify_workspace', scope(work[name]))
        finally:
            shutdown_suite_daemons()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('binary', type=Path)
    parser.add_argument('out', type=Path)
    parser.add_argument('--registered', action='store_true')
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError('enable assertions')
    for line in (HERE/'inputs.sha256').read_text().splitlines():
        expected, path = line.split('  ')
        assert digest(HERE/path) == expected, path
    sha = digest(args.binary)
    assert sha == 'ddcc7bccf4073aeea1931af1a08dff216fc774e1ef4ce1493758e62a4d5e16df'
    args.out.mkdir()
    record(args.out, server=sha, registered=args.registered, inputs=digest(HERE/'inputs.sha256'))
    for version in (('93', '51', '74') if args.registered else (None,)):
        with tempfile.TemporaryDirectory() as temp:
            arm(args.binary.resolve(), args.out, version, Path(temp))


if __name__ == '__main__':
    main()
