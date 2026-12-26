"""Record one maintained guarded-publication matrix through two HTTP clients."""
from concurrent.futures import ThreadPoolExecutor
import ctypes
import gzip
from itertools import product
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Barrier
from time import monotonic_ns

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path[:0] = [str(HERE.parent/'PROVIDER-REVISION-BINDING-01'), str(ROOT/'draft/build/server/tests')]
import check as f
from mcp_e2e import apply_request, scope, server, shutdown_suite_daemons

TABLES = {'shadow': (42, ['arch', 'new_fallback']),
          'tie': (42, ['new_fallback', 'arch', 'os']),
          'weak': (43, ['new_fallback', 'arch'])}
AXES = [f.AXIS[i] for i in (3, 1, 2)]


def collect(reader, editor, evidence, development=False):
    evidence['schema'], = [t for t in reader.request('tools/list')['tools'] if t['name']=='commit_workspace']
    assert 'provider_selection' in evidence['schema']['inputSchema']['properties']
    def rpc(key, method, args, writer=False):
        client = editor if writer else reader
        start = monotonic_ns()
        reply = client.client.call_tool(method, args)
        stop = monotonic_ns()
        row = dict(key=key, method=method, args=args, writer=writer, start=start, stop=stop, reply=reply)
        evidence['calls'].append(row)
        if reply.get('isError'):
            return json.loads(reply['content'][0]['text'])
        return reply['structuredContent']

    def edit(key, w, ops, writer=True):
        return rpc(key, 'apply_change_set', apply_request(w['workspace_id'], w['revision'], key, ops), writer)

    def query(key, subject):
        return rpc(key, 'find_functions_by_parameter_types',
                   dict(scope=subject, parameters=[], target='linux-x86_64'))

    def inspect(key, w):
        return rpc(key, 'inspect_spg', dict(workspace_id=w['workspace_id']))

    def version(label, expected='1'):
        return dict(op='set_version', version=label, expected_version=expected)

    w = rpc('create', 'create_package', dict(name=f.NAME, language_version='2.5.8.1.1'), True)
    original = ['fallback', 'arch']
    initial = edit('initial', w, [version('1', None),
        *(op for k, v in f.VALUES.items() for op in f.provider(k, v)),
        *f.interface('base', 40, export=True),
        *(f.bind(f.local('base'), f.local(k), a) for k, a in zip(original, AXES))])
    ids = initial['identities']
    base = rpc('base', 'commit_workspace', scope(initial), True)
    ref = dict(snapshot_id=base['snapshot_id'])
    rpc('original', 'inspect_spg', ref)

    def change(tag, minimum, rows, prior):
        return [*f.interface(tag, minimum, export=True),
                *(f.bind(f.local(tag), ids[n], AXES[j], ids[prior[j]] if j<len(prior) else None)
                  for j, n in enumerate(rows))]

    matrix = list(product(TABLES, ['fresh','candidate','retained'], ['publish','edit','barrier']))
    matrix += list(product(TABLES, ['override'], ['publish','edit','barrier']))
    fixtures = TABLES
    if development:
        fixtures = {'lower': (41, ['fallback','exact']),
                    'mixed': (41, ['fallback','os','exact']),
                    'strict': (45, ['new_fallback','exact'])}
        matrix = [(case,'fresh','publish') for case in fixtures]
        matrix += [('lower','retained','edit'), ('mixed','override','edit'),
                   ('lower','override','publish'), ('mixed','candidate','barrier')]
    for i, (case, policy, schedule) in enumerate(matrix):
        k = f'{i:02d}.'
        cached, = [x for x in query(k+'cache', ref)['matches'] if x.get('interface_name') == f.QUALIFIED]
        draft = rpc(k+'open', 'open_workspace', ref)
        limit, rows = fixtures[case]
        w = edit(k+'prepare', draft, [version(str(10+i)), *change('active', limit, rows, original)])
        inspect(k+'before', w)
        query(k+'discovery', scope(w))
        pin = dict(policy='candidate' if policy=='override' else policy, target='linux-x86_64', interface_name=f.QUALIFIED,
                   base_snapshot=ref['snapshot_id'], base_impl_hash=cached['impl_hash'],
                   base_contract_hash=cached['contract_hash'], interface_hash=w['identities']['active'],
                   contract_hash=w['identities']['active_contract'])
        if policy == 'retained':
            fork = rpc(k+'fork', 'open_workspace', ref)
            author = edit(k+'retain', fork, [version(str(100+i))], False)
            pin.update(interface_hash=ids['base'], contract_hash=ids['base_contract'])
        elif policy == 'override':
            author = edit(k+'override', w, [f.bind(pin['interface_hash'], cached['impl_hash'], f.TARGET)], False)
        else:
            author = w
        inspect(k+'subject', author)
        def publish():
            return rpc(k+'publish', 'commit_workspace', dict(scope(author), provider_selection=pin))
        def replace():
            new = ['new_fallback', 'new_fallback'] + (['exact'] if len(rows)==3 else [])
            ops = change('later', 44, new, rows)
            if policy == 'override':
                ops.append(f.bind(f.local('later'), ids['new_fallback'], f.TARGET, ids['arch']))
            return edit(k+'edit', author if policy=='override' else w, ops)

        if schedule == 'publish':
            result = publish()
            replace()
        elif schedule == 'edit':
            replace()
            result = publish()
        else:
            gate = Barrier(2, timeout=15)
            def ready(job):
                gate.wait()
                return job()
            with ThreadPoolExecutor(2) as pool:
                a, b = [pool.submit(ready, job) for job in (publish, replace)]
                result = a.result()
                b.result()
        inspect(k+'after', w)
        rpc(k+'catalog', 'inspect_spg', {})
        if 'snapshot_id' in result:
            snapshot = dict(snapshot_id=result['snapshot_id'])
            rpc(k+'published', 'inspect_spg', snapshot)
            query(k+'lookup', snapshot)
            build = rpc(k+'build', 'build_package', dict(**snapshot, target='linux-x86_64',
                                                        artifact_kind='c_shared', optimize=False))
            path = Path(build['artifact'])
            before = f.sha(path)
            get = ctypes.CDLL(str(path)).llmlang_c_provider_revision_get
            get.argtypes, get.restype = [], ctypes.c_int32
            evidence['effects'][k] = dict(snapshot_id=snapshot['snapshot_id'], image=before, value=get())
            assert f.sha(path) == before
        assert len(evidence['calls']) <= 560


def main(exe, store, out):
    if not __debug__ or store not in ('memory','json','sqlite') or out.exists():
        raise SystemExit('use assertions, a registered store and a new output')
    for line in (HERE/'inputs.sha256').read_text().splitlines():
        expected, relative = line.split('  ')
        assert f.sha(ROOT/relative) == expected
    data = dict(server=f.sha(exe), store=store, calls=[], effects={},
                head=subprocess.check_output(['git','rev-parse','HEAD'], cwd=ROOT, text=True).strip())
    try:
        with TemporaryDirectory() as temp:
            try:
                with server(exe, Path(temp), state_store=store, timeout=160) as reader, \
                     server(exe, Path(temp), state_store=store, timeout=160) as editor:
                    collect(reader, editor, data)
            finally:
                shutdown_suite_daemons()
    except BaseException as error:
        data['interruption'] = repr(error)
        raise
    finally:
        with out.open('xb') as stream:
            stream.write(gzip.compress(json.dumps(data, sort_keys=True).encode(), mtime=0))


if __name__ == '__main__':
    main(Path(sys.argv[1]).resolve(), sys.argv[2], Path(sys.argv[3]))
