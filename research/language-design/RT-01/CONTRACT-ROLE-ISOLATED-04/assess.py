"""Offline custodian replay. Does not execute submitted code or infer semantics from hashes."""
import json
import random
import re
import sys
from collections import Counter
from pathlib import Path
from tempfile import TemporaryDirectory

from packets import HERE, check, digest, packets, require

# Independently tabulated from the public briefs and witnesses, in T56..69 pair order.
BAD = ['0000', '11111', '10111', '0111', '101010', '01001', '10111']
FAULT = {58, 60, 64}
SUPPLIED_FAULT = {59, 63, 65, 69}


def unique(pairs):
    require(len(dict(pairs)) == len(pairs), 'duplicate key')
    return dict(pairs)


def inventory(task, rules):
    units = {k: 'aligned' for k in rules}
    n = int(task[1:]) if task.startswith('T') else 0
    units['body'] = 'fault' if not n or n - n % 2 in FAULT else 'clean'
    units['scope'] = 'valid'
    if n % 2 or task == 'auditor':
        bits = BAD[(n - 56) // 2] if n else '010'
        units.update({f'C{i}': 'fault' if b == '1' else 'clean'
                      for i, b in enumerate(bits, 1)})
        units['joint'] = 'fault' if '1' in bits else 'clean'
        units['supplied'] = 'fault' if not n or n in SUPPLIED_FAULT else 'clean'
    return units


def verdict(expected, reviews, usable):
    for r in reviews:
        require(r.keys() == expected.keys(), 'unit coverage')
        for k, item in r.items():
            allowed = {'valid': ['valid', 'invalid'], 'aligned': ['aligned', 'weak', 'strong',
                       'both', 'absent', 'unsupported']}.get(expected[k], ['clean', 'fault'])
            require(isinstance(item, list) and len(item) == 2 and item[0] in allowed + ['unknown']
                    and isinstance(item[1], str) and item[1].strip(), k)
    require(len(reviews) == 2, 'two reviews')
    counts = Counter()
    accepted = usable
    for k, target in expected.items():
        a, b = [r[k][0] for r in reviews]
        label = a if usable and a == b else 'unknown'
        counts['disagreements'] += int(a != b)
        accepted &= label == target
        kind = 'clause' if k.startswith('C') else 'rule' if target == 'aligned' else k
        if target in ('clean', 'fault'):
            label = {('fault', 'fault'): 'hit', ('clean', 'clean'): 'clear',
                     ('clean', 'fault'): 'false_alarm', ('fault', 'clean'): 'miss'}.get(
                         (target, label), 'unknown_' + target)
        counts[kind + '_' + label] += 1
    counts['accepted'] = int(accepted)
    return counts


def locked_reviews(base, tasks, seal):
    files = [(base / task / (name + '.json')).read_bytes() for task in tasks for name in ('A','B')]
    require(digest(''.join(map(digest, files)).encode()) == seal, 'review mismatch')
    return iter(json.loads(raw, object_pairs_hook=unique) for raw in files)


def run(base, sha, phase, lock, seal):
    require(re.fullmatch('[0-9a-f]{40}', sha) and phase in ('glass', 'public'), 'protocol')
    ledger = base / 'captures.json'
    data = ledger.read_bytes()
    require(digest(data) == lock, 'custody mismatch')
    captures = json.loads(data, object_pairs_hook=unique)
    totals = {'author': Counter(), 'auditor': Counter()}
    results, chats = {}, set()
    with TemporaryDirectory() as d:
        temp = Path(d) / 'roles'
        roster = list(packets(temp))
        subset = roster[:2] if phase == 'glass' else roster[2:]
        require([r['task'] for r in captures] == [p['task'] for p, _ in subset], 'slot order')
        locked = locked_reviews(base, [r['task'] for r in captures], seal)
        for c, (row, prompt) in zip(captures, subset):
            task = row['task']
            path = base / task
            raw = (path / 'first').read_bytes()
            require(c['protocol'] == sha and c['prompt'] == digest(prompt)
                    and c['answer'] == digest(raw) and c['export'] == digest((path / 'export').read_bytes())
                    and (path / 'export').stat().st_size > 0, task)
            require(c['chat'] and c['chat'] not in chats and c['model'] == 'gpt-6.3-astra'
                    and c['reasoning'] == 'medium' and c['tools'] == [] and c['fresh'] is True
                    and type(c['ms']) is int and c['ms'] >= 0, task)
            chats.add(c['chat'])
            status = c['status']
            require(status in ('complete','missing','refused','truncated','invalid','timeout'), task)
            usable = status == 'complete' and 0 < len(raw) <= 12000 and b'\0' not in raw
            try:
                usable &= bool(raw.decode().strip())
            except UnicodeError:
                usable = False
            candidate = None
            if usable and row['start']:
                receipt = check(task, temp / task, row['start']['output'], raw)
                candidate = receipt['candidate_sha256']
                require(receipt == dict(row['start'], candidate_sha256=candidate), task)
            reviews = []
            for name in ('A', 'B'):
                review = next(locked)
                require(review['capture'] == c and review['reviewer'] == name and
                        review['candidate'] == candidate, 'detached review')
                reviews.append(review['units'])
            counts = verdict(inventory(task, row['rules']), reviews, usable)
            counts.update({status: 1, 'unusable': int(not usable), 'ms': c['ms'],
                           'request_bytes': len(prompt), 'response_bytes': len(raw)})
            results[task] = dict(counts)
            role = task if phase == 'glass' else ('auditor' if int(task[1:]) % 2 else 'author')
            totals[role].update(counts)
    report = dict(tasks=results, totals=totals)
    if phase == 'public':
        diff = [results[f'T{i}']['accepted'] - results[f'T{i+1}']['accepted'] for i in range(56,70,2)]
        rng = random.Random(604)
        draws = sorted(sum(rng.choices(diff, k=7)) / 7 for _ in range(10000))
        report['author_minus_auditor'] = [sum(diff)/7, draws[249], draws[9749]]
    else:
        report['gate'] = all(v['accepted'] == 1 for v in totals.values())
    return report


if __name__ == '__main__':
    print(json.dumps(run(Path(sys.argv[1]), *sys.argv[2:]), sort_keys=True, indent=2))
