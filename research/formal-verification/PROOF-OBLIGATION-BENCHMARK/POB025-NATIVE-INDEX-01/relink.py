"""Rebuild only server crates against a trusted, matching Cargo debug target."""
from hashlib import sha256
import json
import os
from pathlib import Path
from subprocess import check_output, run
import sys

debug, output = [Path(arg).resolve() for arg in sys.argv[1:]]
if not check_output(['rustc', '--version'], text=True).startswith('rustc 1.85.1 '):
    raise ValueError('expected Rust 1.85.1')
output.mkdir()
os.environ.update(CARGO_MANIFEST_DIR=str(Path('draft/build/server').resolve()),
                  CARGO_PKG_VERSION='0.1.0')
for kind, stem in [('lib', 'lib'), ('bin', 'main')]:
    spec, = debug.glob(f'.fingerprint/llmlang-server-*/{kind}-*.json')
    args = ['rustc', '--edition=2021', '--crate-type', kind, '--crate-name', 'llmlang_server',
            '-L', 'dependency='+str(debug/'deps'), '-C', 'debuginfo=0', '--out-dir', str(output)]
    hashes = {}
    for _, name, _, pin in json.loads(spec.read_bytes())['deps']:
        if name == 'llmlang_server':
            artifact = output/'libllmlang_server.rlib'
        else:
            fp, = [p for p in debug.glob('.fingerprint/*/lib-'+name)
                   if p.read_text().strip() == pin.to_bytes(8, 'little').hex()]
            crate, suffix = fp.parent.name.rsplit('-', 1)
            artifact = debug/'deps'/('lib'+crate.replace('-', '_')+'-'+suffix+'.rlib')
        hashes[name] = sha256(artifact.read_bytes()).hexdigest()
        args.extend(['--extern', name+'='+str(artifact)])
    args.append(f'draft/src/server/{stem}.rs')
    print(json.dumps(dict(command=args, inputs=hashes), sort_keys=True), flush=True)
    run(args, check=True)
