"""Offline private commissioning boundary. Accept only metadata, never read or emit private solutions."""
from datetime import date
from pathlib import Path
import json
import re
import sys

from route import BASE, grid, require

PINS = ('assignment','baseline','rules','oracle','reference','negative','positive_receipt',
        'negative_receipt','witness','permissions','budget','review','behavior','lineage')


def check(rows, exposed):
    # Exposed contains canonical behavior and lineage digests for all development and retired work.
    require(exposed and all(re.fullmatch('[a-f0-9]{64}', h) for h in exposed), 'exposure inventory')
    expected = [(t, f'{t}-{i:02}', change, fixture)
                for t, pairs in grid().items() for i,(change,fixture) in enumerate(pairs,1)]
    require(len(rows) == len(expected), 'incomplete commission')
    seen = set(exposed)
    groups = {}
    for row, subject in zip(rows, expected):
        task, cell, change, fixture = subject
        require((row['task'],row['cell'],row['change'],row['condition']) == subject
                and row['parent'] == BASE, 'wrong subject')
        require(row['author'] and row['reviewer'] and row['author'] != row['reviewer'], 'reviewer')
        date.fromisoformat(row['date'])
        require(row['split'] == 'validation', 'confirmation requires separate commission')
        require(row['cluster'] == (task if task < 'T56' else f'pair-{int(task[1:])//2}'), 'cluster')
        require(re.fullmatch('[a-z0-9-]+',row['study']), 'study')
        require(row['baseline'] not in exposed and row['witness'] not in exposed, 'exposed fixture')
        require(all(re.fullmatch('[a-f0-9]{64}',row[k]) for k in PINS), 'missing pin')
        require(row['reference'] != row['negative'] and row['positive_receipt'] != row['negative_receipt']
                and row['disposition'] == ['accepted','rejected'] and row['reason'].strip(), 'controls')
        for field in ('assignment','behavior','positive_receipt','negative_receipt','study'):
            value = row[field]
            require(value and value not in seen, 'duplicate or reused')
            seen.add(value)
        require(row['lineage'] not in exposed, 'development lineage')
        # Related subjects cannot cross split, even under different task numbers.
        for group in (row['lineage'], row['baseline'], task if task < 'T56' else int(task[1:])//2):
            require(groups.setdefault(group,row['split']) == row['split'], 'split leakage')
    return 'metadata consistent only, independent inspection still required'


if __name__ == '__main__':
    print(check(json.loads(Path(sys.argv[1]).read_bytes()),set(json.loads(Path(sys.argv[2]).read_bytes()))))
