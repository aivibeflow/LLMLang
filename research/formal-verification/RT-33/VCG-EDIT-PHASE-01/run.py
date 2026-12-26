import gzip
import hashlib
import json
import os
import shutil
import sys
import threading
from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory
from time import perf_counter_ns as clock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / 'draft/build/server/tests'))
import mcp_e2e as m
from mcp_e2e import local
from state_composition_target import invariant


def rss(pid):
    base = Path('/proc') / str(pid)
    try:
        pages = int((base / 'statm').read_text().split()[1])
        children = set()
        for path in (base / 'task').glob('*/children'):
            try:
                children.update(path.read_text().split())
            except OSError:
                pass
        return pages * os.sysconf('SC_PAGE_SIZE') // 1024 + sum(map(rss, children))
    except (OSError, IndexError):
        return 0


@contextmanager
def session(directory):
    files = [directory / name for name in ('journal', 'trace')]
    directory.mkdir()
    for key, path in zip(('LLMLANG_TIMING_JOURNAL', 'VC_TRACE'), files):
        path.touch()
        os.environ[key] = str(path)
    state = directory / 'daemon'
    try:
        with m.server(exe, state) as client:
            pid = m.SUITE_DAEMONS[str(state.resolve())]['pid']

            def measure(request):
                for path in files:
                    path.write_text('')
                samples = []
                done = threading.Event()

                def monitor():
                    while True:
                        samples.append(rss(pid))
                        if done.wait(.002):
                            break

                thread = threading.Thread(target=monitor)
                thread.start()
                start = clock()
                try:
                    reply = client.call('verify_workspace', m.scope(request))
                    elapsed = clock() - start
                finally:
                    done.set()
                    thread.join()
                events, trace = [[json.loads(x) for x in path.read_text().splitlines()] for path in files]
                return dict(reply=reply, ns=elapsed, samples=len(samples), kib=max(samples),
                            events=events, trace=trace)

            yield client, measure
    finally:
        m.stop_suite_daemon(state)


def contract(name, formula):
    return dict(op='put_contract', id=name, rules=[dict(kind='ensures', predicate=formula)])


def function(body, proof='goal'):
    return dict(op='put_function', id='fn1', signature='() -> I32', canonical_body=body,
                provided_contract=local(proof))


def bind(interface, previous=None):
    return dict(op='bind', interface=interface, implementation=local('fn1'),
                expected_implementation=previous)


def export(name, body, goal, provided=None):
    return [contract('goal', goal), *([contract('exact', provided)] if provided else []),
            function(body, 'exact' if provided else 'goal'),
            dict(op='put_interface', id='api', name=name, public_contract=local('goal')),
            bind(local('api'))]


def edit(c, w, ops):
    req = m.apply_request(w['workspace_id'], w['revision'], 'change' + str(w['revision']), ops)
    return dict(ops=ops, applied=c.call('apply_change_set', req))


def new(c, name, version, ops):
    w = c.call('create_package', dict(name=name, language_version='2.5.8.1.1'))
    return edit(c, w, [dict(op='set_version', version=str(version), expected_version=None)] + ops)


def test(c, measure, row, commit=True):
    w = row['applied']
    row['runs'] = [measure(w), measure(w)]
    ok = row['runs'][1]['reply']['report']['ok']
    if commit:
        saved = c.call('commit_workspace', m.scope(w), succeeds=ok)
        row['commit'] = saved
        if ok:
            row['published'] = m.published_verification_runs(saved['package_path'])
    print(w['revision'], row['runs'][0]['reply']['report']['ok'], flush=True)
    return row


def provider(c, measure, v):
    n, lo = [(7, 0), (7, 0), (7, -1), (7, 1), (8, 0), (-1, -1), (-1, 0)][v-1]
    body = '{ return 5i32 + 2i32; }' if v == 2 else '{ return %di32; }' % n
    return test(c, measure, new(c, 'supply', v, export('read', body, f'result >= {lo}', f'result == {n}')))


def pin(v, expected=None):
    return dict(op='pin_dependency', name='supply', version=str(v), expected_version=expected)


def state_ops(kind, second):
    part = dict(name='part', struct_impl_hash=local('base'))
    if second:
        part['struct_impl_hash'] = second
    return ([invariant('inner', ['amount'], 'ge'),
             dict(op='put_structure', id='base', name='cells.Base', copy_policy='copyable',
                  parents=[], fields=[dict(name='amount', type='I64')], contract_hash=local('inner'))]
            if not second else []) + [
        invariant('outer', ['part', 'amount'], 'lt' if second else 'ge'),
        dict(op='put_structure', id='box', name='cells.Bad' if second else 'cells.Good',
             copy_policy='copyable', contract_hash=local('outer'),
             parents=[part] if kind == 'parent' else [],
             fields=[] if kind == 'parent' else [dict(name='part', type=dict(struct_impl_hash=part['struct_impl_hash']))])]


def sequence(root, key, fresh, providers):
    out = dict(imports=[])
    with session(root) as (c, measure):
        if key.isdigit():
            for v in ('1', key):
                pub = providers[v]['commit']
                got = c.call('import_package', dict(path=pub['package_path']))
                assert got['snapshot_id'] == pub['snapshot_id']
                out['imports'].append(got)
            before = new(c, 'demand', 1, [pin(key if fresh else 1)] +
                         export('probe', '{ supply::read() }', 'result >= 0'))
        elif key in ('parent', 'embedded'):
            before = new(c, 'cells', 1, state_ops(key, None))
        else:
            before = new(c, 'loops', 1, export('probe', '{ return 0i32; }', 'result == 0'))
        if not fresh:
            out['base'] = test(c, measure, before, False)
        w = before['applied']
        ids = w['identities']
        if key.isdigit():
            target = before if fresh else edit(c, w, [pin(key, '1')])
        elif key in ('parent', 'embedded'):
            target = edit(c, w, state_ops(key, ids['base']))
        else:
            body = '{ let mut i = 3i32; while i > 0i32 { i = i - %di32; } return i; }' % (key == 'down')
            def replacement(text):
                return [dict(function(text), provided_contract=ids['goal']), bind(ids['api'], ids['fn1'])]
            out['loop'] = replacement(body)
            out['refusals'] = []
            for i in range(2):
                req = m.apply_request(w['workspace_id'], w['revision'], f'loop{i}', out['loop'])
                t = clock()
                failure = c.call('apply_change_set', req, succeeds=False)
                out['refusals'].append(dict(reply=failure, ns=clock()-t))
            body = '{ return 3i32 - %di32 - %di32 - %di32; }' % ((int(key == 'down'),) * 3)
            target = edit(c, w, [dict(function(body), provided_contract=ids['goal']), bind(ids['api'], ids['fn1'])])
        out['start'] = before['applied']
        out['target'] = test(c, measure, target)
    return out


if __name__ == '__main__':
    exe = Path(sys.argv[1]).resolve()
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    data = dict(cpu=cpu, providers={}, cases={}, tools={})
    for file in [exe, Path(shutil.which('boogie')), Path(shutil.which('z3')), HERE/'run.py', HERE/'build.py']:
        data['tools'][str(file)] = hashlib.sha256(file.read_bytes()).hexdigest()
    with TemporaryDirectory() as name:
        root = Path(name)
        try:
            for v in range(1, 8):
                print('provider', v)
                with session(root / str(v)) as pair:
                    data['providers'][str(v)] = provider(*pair, v)
            for k in ['2', '3', '4', '5', '6', 'parent', 'embedded', 'down', 'still']:
                data['cases'][k] = {}
                for fresh in [False, True]:
                    tag = 'fresh' if fresh else 'edit'
                    print(k, tag)
                    data['cases'][k][tag] = sequence(root / (k + tag), k, fresh, data['providers'])
        finally:
            Path(sys.argv[2]).write_bytes(gzip.compress(json.dumps(data).encode(), mtime=0))
