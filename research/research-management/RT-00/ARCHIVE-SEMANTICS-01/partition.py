"""Print the frozen review queues without opening any study payload."""
from collections import defaultdict, Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess

BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
TREE = '426c4486c9ee80b6ae3a73b73bf8c6ab5eb51958'
INDEX = 'a53afb2e2e0629bc80295b0a49909bf758990ca4'
HERE = Path(__file__).resolve().parent


def kind(path, role):
    if role in ('metadata', 'template'):
        return role
    if role != 'artifact-pending':
        return 'document-' + role
    if path.endswith('.csv.gz'):
        return 'paired-csv'
    ext = Path(path).suffix.lower()
    for group, extensions in [
        ('container', '.gz .xz .zip'),
        ('structured', '.json .jsonl .ndjson .xml .toml'),
        ('table', '.csv .tsv .psv'),
        ('figure', '.png .svg .jpg .pdf'),
        ('proof', '.lean .thy .tla .dfy .bpl .smt2 .lrat .alethe .cpc .mlw'),
        ('program', '.py .rs .c .h .cc .cpp .go .mjs .js .cjs .sh .java .ll .s .wat'),
    ]:
        if ext in extensions.split():
            return group
    return 'other'


def queues():
    git = lambda *args: subprocess.check_output(['git', *args])
    if git('rev-parse', BASE + ':research').decode().strip() != TREE:
        raise ValueError('wrong research tree')
    inventory = HERE.parent / 'CLAIM-INVENTORY-01/inventory.jsonl'
    if git('hash-object', str(inventory)).decode().strip() != INDEX:
        raise ValueError('inventory drift')
    entries = {}
    for line in git('ls-tree', '-rzl', BASE, 'research').decode().split('\0')[:-1]:
        fields, path = line.split('\t', 1)
        mode, obj, blob, size = fields.split()
        if obj != 'blob' or path in entries:
            raise ValueError(path)
        entries[path] = (blob, int(size))
    bins = defaultdict(list)
    for line in inventory.read_bytes().splitlines():
        group, path, blob, size, role, *_ = json.loads(line)
        if entries.pop(path) != (blob, size):
            raise ValueError(path)
        bins[group, kind(path, role)].append((path, blob, size))
    if entries:
        raise ValueError('unassigned paths')
    return bins


if __name__ == '__main__':
    totals = Counter()
    print('area\tqueue\tpaths\tbytes\tsha256')
    for (group, queue), members in sorted(queues().items()):
        totals[queue] += len(members)
        encoded = json.dumps(sorted(members), separators=(',', ':')).encode()
        print(group, queue, len(members), sum(x[2] for x in members),
              sha256(encoded).hexdigest(), sep='\t')
    for queue, count in sorted(totals.items()):
        print('*', queue, count, '-', '-', sep='\t')
