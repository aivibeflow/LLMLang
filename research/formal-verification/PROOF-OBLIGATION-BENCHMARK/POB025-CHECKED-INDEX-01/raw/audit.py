"""Check the retained build and transcripts without conducting another trial."""
from hashlib import sha256
from pathlib import Path
import gzip
import json
import subprocess

here = Path(__file__).resolve().parent
source = '2fcdcd2a06df4ab8da3253bfa56e143565fc5dff'
run = json.loads((here/'run.json').read_bytes())


def require(test, reason):
    if not test:
        raise ValueError(reason)


def git(*args):
    return subprocess.check_output(['git', *args])


def check(name, digest):
    data = ((here/name).read_bytes() if (here/name).exists()
            else gzip.decompress((here/(name+'.gz')).read_bytes()))
    require(sha256(data).hexdigest() == digest, name)


require(run['head'] == source and not run['status'], 'checkout')
require(run['tree'] == git('rev-parse', source+'^{tree}').decode().strip(), 'tree')
for path, oid in run['sources'].items():
    require(git('rev-parse', source+':'+path).decode().strip() == oid, path)
require(run['lock'] == sha256(git('show', source+':draft/build/server/Cargo.lock')).hexdigest(), 'lock')
check('graph.txt', run['graph'])
require(len(run['features']) == 2 and all(json.loads(x['features']) == []
        and not x['rustflags'] for x in run['features'].values()), 'profile')
require(run['build_ns'] < 1800 * 10**9, 'build budget')
for step, name, output, limit in zip(run['runs'], ['build','probe','check'],
                                     ['build.stdout','observations.jsonl','controls.txt'],
                                     [1800,180,60], strict=True):
    require(step['exit'] == 0 and 0 < step['elapsed_ns'] <= limit * 10**9, name)
    for f in (name+'.stderr', output):
        check(f, step[f])
    print(name, step['elapsed_ns'])
for label, line in zip(['direct_reference','direct_alternative','direct_shifted'],
                       (here/'observations.jsonl').read_bytes().splitlines(), strict=True):
    row = json.loads(line)
    require(row['label'] == label and row['binary'] == run['server'], label)
    report = row['preview']['report']['report']
    payload = row['commit'].get('structuredContent') or json.loads(row['commit']['content'][0]['text'])
    print(label, report['status'], row['applied']['identities'][label],
          payload.get('snapshot_id', payload.get('code')))
    if 'sequence_checks' in report:
        for role in report['sequence_checks']:
            print(role['kind'], role['index_proof']['subject'], len(role['index_proof']['rows']))
    else:
        evidence, = [r['bounded_index'] for r in report['unsupported'] if 'bounded_index' in r]
        print('O1, O2 and redirects', sum(r['bounds'] for r in evidence['cases']),
              sum(r['selection'] for r in evidence['cases']),
              sum(r['loaded_slot'] is None for r in evidence['cases']))
