"""Run from repository root. Supply output directory, debug server and Z3."""
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile
from types import SimpleNamespace

Path = pathlib.Path
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path[:0] = [str(HERE.parent / 'SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01'),
                str(ROOT / 'draft/build/server/tests'), str(ROOT / 'draft/build/server')]
import check as previous
from mcp_e2e import scope, server, stop_suite_daemon
from package_certificates_target import import_stdlib


def roster():
    rows, faults = previous.archive(ROOT)
    for name in ('first', 'zip'):
        row = rows[name]
        yield name, row['wire'], row['manifest'], row['payload'][64:]
    for name, manifest, wire, size in faults:
        yield name, wire, manifest, [0] * size
    raw = json.loads((HERE.parent / 'BOOL-DECODER-CONFORMANCE-01/raw.json').read_bytes())
    for r in raw['runs']:
        if r['opt'] == '0':
            yield r['id'], r['wire'], rows['first']['manifest'], list(map(int, r['proof'].split(',')))


def compile_probe(work):
    source = ROOT / previous.KERNEL
    assert previous.digest(source) == '4727c8640fbbd309aeb589b6636764ebe5ef3d1f905299d6381ea1f0072349dd'
    rust = source.read_text()
    core = (rust[rust.index('const MAX_VARIABLES'):rust.index('const KEY_BYTES')]
            + rust[rust.index('enum Term'):rust.index('pub(super) fn key')])
    (work / 'core.rs').write_text(core)
    shutil.copy(HERE / 'probe.rs', work)
    subprocess.run(['rustc', '--edition=2021', '-O', '--remap-path-prefix', f'{work}=/probe',
                    'probe.rs', '-o', 'probe'], cwd=work, check=True, timeout=900)
    return work / 'probe'


def service(args, work):
    state = work / 'policy'
    try:
        with server(args.server, state, state_store='json') as client:
            ws = import_stdlib(client)
            inspect = {'workspace_id': ws['workspace_id']}
            before = client.call('inspect_workspace', inspect)
            req = scope(ws) | {'evidence_policy': 'strict'}
            errors = {op: client.call(op, req, succeeds=False)
                      for op in ('verify_workspace', 'commit_workspace')}
            assert before == client.call('inspect_workspace', inspect)
    finally:
        stop_suite_daemon(state)
    rows, _ = previous.archive(ROOT)
    return dict(request=req, errors=errors, unchanged=True, subjects=rows,
                cold=previous.cold_import(args, work, rows))


def main():
    assert __debug__
    out, binary, z3 = map(lambda p: Path(p).resolve(), sys.argv[1:])
    out.mkdir(exist_ok=True)
    args = SimpleNamespace(server=binary, z3=z3)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        probe = compile_probe(work)
        data = dict(rustc=subprocess.check_output(['rustc', '-vV'], text=True),
                    probe=previous.digest(probe), server=previous.digest(binary),
                    z3=previous.digest(z3), runs=[])
        for i, (name, wire, manifest, suffix) in enumerate(roster()):
            key = previous.key(manifest, wire)
            response = subprocess.check_output([probe, wire, key, ','.join(map(str, suffix)),
                                                'all' if i < 2 else 'one'], timeout=900)
            solver = None
            if i < 6:
                solver = subprocess.check_output([z3, '-in'], text=True, timeout=15,
                                                 input=wire + '\n(check-sat)\n')
            data['runs'].append(dict(name=name, wire=wire, key=key, suffix=suffix,
                                     result=json.loads(response), solver=solver))
            (out / 'raw.json').write_text(json.dumps(data, indent=2) + '\n')
        (out / 'service.json').write_text(json.dumps(service(args, work), indent=2) + '\n')


if __name__ == '__main__':
    main()
