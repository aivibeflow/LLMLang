"""Pin public brief, prerequisite graph, relevant implementation sources and unresolved setup."""
import json
from hashlib import sha256
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = 'b51729bef30722a5e15255a56436af19a9599cd6'


def fingerprint(path):
    return sha256(path.read_bytes()).hexdigest()


def build():
    pre = json.loads((HERE.parent/'PUBLIC-ASSIGNMENT-PREFLIGHT-01/evidence.json').read_bytes())['records']
    index = json.loads((HERE.parent/'PUBLIC-CALIBRATION-ROSTER-01/evidence.json').read_bytes())['assignments']
    needs = (HERE/'starter-needs.txt').read_text().splitlines()
    assert len(needs)==55
    rows = {}
    for number, line in enumerate(needs,1):
        task, gap = line.split(' ',1)
        assert task == f'T{number:02}'
        rec = pre[task]
        source = ROOT / rec['source']
        assert fingerprint(source) == rec['source_sha256']
        start, = re.findall(r'^\*\*Starting point\.\*\* .+$',source.read_text(),re.M)
        parents = sorted(set(re.findall(r'T\d\d',start)))
        assert parents == rec['starting_assignments']
        if task == 'T40':
            assert 'T36–T39' in start
            parents = ['T36','T37','T38','T39']
        chain = sorted(set(parents).union(*(rows[t]['closure'] for t in parents)))
        dirs = {(ROOT/path).parent for path in index[task]['receipts']}
        assert len(dirs)==1
        directory, = dirs
        assert (directory/'run.py').is_file() and 'SEALED' not in directory.name
        files = sorted(p for p in directory.iterdir() if p.suffix in ('.py','.rs','.c','.sh'))
        rows[task] = dict(brief=rec['source'],sha256=rec['source_sha256'],starting_point=start,
                          kind=rec['starter_class'],parents=parents,closure=chain,requirement=gap,
                          proposal={'T01':'create_package','T02':'import T01','T03':'import T01'}.get(task),
                          prior_public_runner=str((directory/'run.py').relative_to(ROOT)),
                          organizer_sources={str(p.relative_to(ROOT)):fingerprint(p) for p in files},
                          parent_runners={t:rows[t]['prior_public_runner'] for t in parents})
    return dict(base=PIN,assignments=rows)


if __name__ == '__main__':
    if not __debug__:
        raise SystemExit('enable assertions')
    data = json.dumps(build(),indent=2,ensure_ascii=False)+'\n'
    if sys.argv[1:]==['--check']:
        assert (HERE/'starters.json').read_text()==data
    else:
        print(data,end='')
