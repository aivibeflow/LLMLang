"""Build in a disposable source copy. No change to the project server."""
from pathlib import Path
import shutil
import subprocess
import sys

repo = Path(__file__).resolve().parents[4]
dest = Path(sys.argv[1]).resolve()
dest.mkdir()
for tree in ('src', 'build', 'packages', 'docs', 'examples'):
    shutil.copytree(repo / 'draft' / tree, dest / 'draft' / tree,
                    ignore=shutil.ignore_patterns('target', '__pycache__'))
shutil.copy(repo / 'draft/RFC.md', dest / 'draft')
shutil.copy(repo / 'language-components.toml', dest)
path = dest / 'draft/src/server/state_solver.rs'
source = path.read_text()


def span(name, start, end, result, kind):
    global source
    i = source.index(start, source.index('fn ' + kind + '('))
    j = source.index(end, i)
    source = (source[:i] + f'    let {result} = super::run_timing::measure("encoder", "{name}", || -> Result<_> {{\n'
              + source[i:j] + f'        Ok({result})\n    }})?;\n' + source[j:])


span('construct inputs', '    let construction =', '    let mut reports',
     '(construction, script, arguments, fields, field_arguments, values, staged_write, observation, mutation, before)',
     'evaluate_construction')
span('substitute predicate', '        let predicate = term', '        let certificate_route',
     'predicate', 'evaluate_construction')
span('assertion', '    let query = format!', '    let values = models', 'query', 'prove_with_certificate')
path.write_text(source)
subprocess.run(['cargo', 'build', '--locked', '--offline', '--manifest-path', 'draft/build/server/Cargo.toml',
                '--bin', 'llmlang-server'], cwd=dest, check=True)
