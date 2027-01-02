"""Collect per-delivery evidence through the system static linker."""
import gzip
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path('research/toolchain-and-collaboration/RT-11/STATIC-IMPORT-CONTRACT-01')
SOURCE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
PHASES = ['prime', 'edit', 'repeat', 'replace', 'unoptimized']
C = """#include <stdio.h>
extern int transform(int);
int main(void) {
  printf("%d %d %d\\n", transform(-13), transform(0), transform(7));
  return 0;
}
"""


def link(payload):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        archive = root / 'input.a'
        archive.write_bytes(payload)
        binary = root / 'client'
        subprocess.run(['cc', '-std=c17', '-x', 'c', '-', '-x', 'none', archive,
                        '-o', binary], input=C.encode(), check=True, timeout=15)
        return list(map(int, subprocess.check_output([binary], timeout=3).split()))


def collect(name, data):
    roster = [(p, r) for p in PHASES for r in ('warm', 'fresh')]
    rows = data['rows']
    if [(x['phase'], x['role']) for x in rows] != roster:
        raise ValueError('wrong roster')
    for row in rows:
        archive = bytes.fromhex(row['archive_hex'])
        digest = sha256(archive).hexdigest()
        if digest != row['archive']['sha256']:
            raise ValueError('wrong archive')
        yield dict(subject=[name, row['phase'], row['role']], archive=digest,
                   native=link(archive), recorded=row['second'], scalar=row['probe'],
                   artifact=row['files']['artifact']['sha256'],
                   same_request=row['request'] == rows[2]['request'],
                   same_response=row['response'] == rows[2]['response'],
                   same_source=row['sources'][0]['text'] == rows[2]['sources'][0]['text'])


def development():
    sys.path.insert(0, 'draft/build/server/tests')
    from c_import_target import make_archive
    with tempfile.TemporaryDirectory() as tmp:
        archive = make_archive(Path(tmp), 'rtprobe', 'int transform(int x){return x+3;}\n')
        return archive.read_bytes()


if __name__ == '__main__':
    if sys.argv[1:] == ['dev']:
        if link(development()) != [-10, 3, 10]:
            raise ValueError('native control')
        print('development link passed')
    elif sys.argv[1:] == ['registered']:
        for name in ('first', 'raw', 'clean'):
            ref = SOURCE + ':' + str(ROOT / (name + '.json.gz'))
            blob = subprocess.check_output(['git', 'cat-file', 'blob', ref])
            for result in collect(name, json.loads(gzip.decompress(blob))):
                print(json.dumps(result, sort_keys=True), flush=True)
    else:
        raise SystemExit('use dev or registered')
