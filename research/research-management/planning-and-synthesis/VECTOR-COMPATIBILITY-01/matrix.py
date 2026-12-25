"""Emit a sparse relation. Each projection retains its own subject namespace."""
import csv
import itertools
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
BASE = 'f25b80b649f1b15fb717574890eefde24e694e25'
ROOT = 'research/research-management/'
OPTION = 'RESEARCH-OPTION-MATRIX-01.md'
DEP = 'RESEARCH-DEPENDENCY-MAP.md'
PROFILES = ['C1', 'C2', 'C3', 'C4']


def source(name):
    return subprocess.check_output(['git', 'show', BASE + ':' + ROOT + name], text=True)


# Positions are one-based in the pinned normalized table.
ANCHORS = {
    (4, 7, 16, 18): [1,2,3,6,14,21,22,25,26,36],
    (5, 10): [4,5,10,11,12,13,15,16,17,27,28,29,30,40],
    (4, 6, 8): [7,8,9,20,23,31,32,42,43,44,45,46],
    (4, 18, 19): [18,19,33,34,35,37,38,39,41],
    (9, 12): [24,48,49,50],
    (17, 23, 24): [47,54,55],
    (7, 8, 14): [51,52],
    (46, 49): [53],
    (30, 43, 48): [56],
    (47, 48, 58): [57,58,59],
}
# Local fixture labels, never aliases for a whole C bundle.
LANES = {
    'parsed': (PROFILES, [4,7,16,47,48,54]),
    'caller': (PROFILES, [7,12,46,68,87,91,93]),
    'rollback': (['C2','C4'], [4,7,16,18,19,30,39]),
    'backend': ([], [7,12,16,23,24,35,39]),
    'move': ([], [4,7,16,19,24,39]),
    'typed': ([], [4,7,16,19,24,39]),
    'read': (['C2','C4'], [4,7,12,16,19,24,39]),
}


def links(n):
    return [f'DEP-{i:03}' for i in sorted(n)]


def build():
    doc = source(OPTION).splitlines()
    deps = source(DEP).splitlines()
    edges = {}
    for i, line in enumerate(deps, 1):
        if line.startswith('| DEP-'):
            key, ends, relation = map(str.strip, line.split('|')[1:4])
            edges[key] = [i, ends, relation]
    lanes = {}
    for row in (HERE/'protocol.md').read_text().splitlines():
        if row.startswith('| ') and row.split()[1] in LANES:
            key, positions, scope = map(str.strip, row.split('|')[1:4])
            profiles, ids = LANES[key]
            lanes[key] = dict(families=list(map(int,positions.split())), local_analogues=profiles,
                              edges=links(ids), scope=scope)
    groups = {i: list(k) for k, g in ANCHORS.items() for i in g}
    families = {}
    bundles = {}
    # Exact evidence hyperlinks also present in a dependency row give secondary
    # provenance. Their presence is never an observation of compatibility.
    def paths(line):
        return set(re.findall(r'\]\(([^)#]+)', line))
    for i, line in enumerate(doc, 1):
        if line.startswith('| **C') and line[5:6] in '1234' and line[6:9]==' — ':
            bundles[line[4:6]] = dict(line=i, bundle=line.split('|')[2].strip(),
                                       core=[1,7,50,51,54,56])
        if not line.startswith('| ') or line.startswith('| Decision ') or len(families)==59:
            continue
        n = len(families)+1
        _, title, options, *scope = line.removesuffix('|').split('|')
        cited = [key for key,(j,*_) in edges.items() if paths(line) & paths(deps[j-1])]
        families[n] = dict(title=title.strip(), alternatives=options.strip(), line=i,
                           support_and_limits='|'.join(scope).strip(), anchors=links(groups[n]),
                           shared_citations=sorted(cited))
    result = dict(base=BASE, options=ROOT+OPTION, dependencies=ROOT+DEP,
                  edges=edges, families=families, profiles=bundles, projections=lanes)
    (HERE/'matrix.json').write_text(json.dumps(result, indent=2, ensure_ascii=False)+'\n')
    with (HERE/'pairs.csv').open('w') as f:
        write = csv.writer(f,lineterminator='\n').writerow
        write(['a','b',*PROFILES,'standalone','whole_bundle'])
        for a,b in itertools.combinations_with_replacement(families,2):
            cells = []
            for profile in [*PROFILES,None]:
                names = [k for k,v in lanes.items() if {a,b} <= set(v['families'])
                         and profile in (v['local_analogues'] or [None])]
                cells.append('+'.join(names) or 'U')
            write([a,b,*cells,'U'])


if __name__ == '__main__':
    build()
