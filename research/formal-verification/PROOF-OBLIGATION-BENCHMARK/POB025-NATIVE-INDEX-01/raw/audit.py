"""Verify the preserved command stream and index raw observations without rerunning a trial."""
import gzip
from pathlib import Path
from hashlib import sha256
import json
import subprocess

root = Path(__file__).resolve().parent
load = lambda name: json.loads((root/name).read_bytes())
record = load('run.json')
source = '6e804d904d3be33c64c147e3997d6138d87a9bec'


def require(test, message):
    if not test:
        raise ValueError(message)


def git(*args):
    return subprocess.check_output(['git', *args])


def revision(name):
    return git('rev-parse', source+':'+name).decode().strip()


require(record['head'] == source and not record['status'], 'checkout')
require(record['server'] == revision('draft/src/server'), 'source')
require(record['lock'] == sha256(git('show', source+':draft/build/server/Cargo.lock')).hexdigest(), 'lock')
for name, blob in record['matching'].items():
    require(revision(name) == blob, name)
for step, tool, limit, stdout in zip(record['runs'], ('relink','probe','check'), (1800,180,60),
                                     ('build.jsonl','observations.jsonl','controls.txt'), strict=True):
    require(step['exit'] == 0 and step['elapsed_ns'] <= limit * 10**9, tool)
    for f in [stdout,tool+'.stderr']:
        content = gzip.decompress((root/(f+'.gz')).read_bytes()) if f == 'relink.stderr' else (root/f).read_bytes()
        require(step[f] == sha256(content).hexdigest(), f)
for line, kind in zip((root/'build.jsonl').read_bytes().splitlines(), ['lib','bin'], strict=True):
    job = json.loads(line)
    argv = job['command']
    require(argv[:5] == ['rustc','--edition=2021','--crate-type',kind,'--crate-name'], kind)
    require('debuginfo=0' in argv, 'flags')
    deps = dict(argv[i+1].split('=',1) for i, token in enumerate(argv) if token == '--extern')
    require(deps.keys() == job['inputs'].keys(), 'dependency roster')
    for name, path in deps.items():
        if name != 'llmlang_server':
            require(record['rlibs_before'][Path(path).name] == job['inputs'][name], name)
names = ['direct_reference','direct_alternative','direct_shifted']
for name, line in zip(names, (root/'observations.jsonl').read_bytes().splitlines(), strict=True):
    r = json.loads(line)
    require(r['label'] == name and r['binary'] == record['server_sha256'], 'subject')
    report = r['preview']['report']['report']
    job, = [item['bounded_index'] for item in report['unsupported'] if 'bounded_index' in item]
    cases = job['cases']
    print(name, report['status'], len(cases), sum(c['bounds'] for c in cases),
          sum(c['selection'] for c in cases), sum(c['loaded_slot'] is None for c in cases),
          job['implementation_hash'])
print('elapsed_ns', sum(step['elapsed_ns'] for step in record['runs']))
