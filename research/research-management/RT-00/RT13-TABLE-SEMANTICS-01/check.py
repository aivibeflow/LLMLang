"""Reconstruct from separate blob reads, a scalar oracle and relational joins."""
from copy import deepcopy
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
from random import Random
import sqlite3
from statistics import quantiles
from subprocess import check_output
import sys

from design import HERE, ROOT, TABLES, HEAD, ADAPTERS, WORK, PROFILES


def require(ok, message):
    if not ok:
        raise ValueError(message)


def outcome(r, s, x, g):
    if r > 1:
        return (1, 1, s)
    if s >= 256:
        return (2, 1, s)
    if (g >> r) % 2 == 0:
        return (3, 18, s)
    y = s + (1-2*r)*x
    trace = 291 + r
    if y not in range(256):
        return (4, trace, s)
    return (0, 16*trace + 5, y)


def checksum(cases, times):
    total = 0
    for case in cases:
        code, path, value = outcome(*case)
        total += ((65536*code + path) * 2**32 + value)
    return (total*times) & (2**64 - 1)


def reference(dev):
    if dev:
        return checksum([(0, 21, 2, 1)], 1)
    u = 4294967295
    domain = list(product([0, 1, 2, u], [0, 1, 17, 254, 255, 256, u],
                          [-2147483648, -256, -255, -1, 0, 1, 17, 255, 256, 2147483647],
                          [0, 1, 2, 3, 4, u]))
    return {'all-success': checksum([(i & 1, 128+(i & 31), i % 31-15, 3)
                                    for i in range(256)], 2048),
            'mixed-status': checksum(Random(331).sample(domain, 256), 2048)}


def summary(series):
    # Scaling first makes the inclusive decile interpolation exact in raw tenths.
    v = [x*10 for x in series]
    q = quantiles(v, n=10, method='inclusive')
    return [len(v), min(v), *[int(q[i]) for i in (0, 4, 8)], max(v)]


def shuffle(rng, items):
    for i in range(len(items), 1, -1):
        j = i
        while j >= i:
            j = rng.getrandbits(i.bit_length())
        items[i-1], items[j] = items[j], items[i-1]


def reconstruct(dev=None):
    db = sqlite3.connect(':memory:')
    db.execute('create table obs(g text,p text,k text,v integer,primary key(g,p,k))')
    sums = reference(dev)
    pins = {path: oid for path, oid, size in json.loads((HERE/'pins.json').read_bytes())}
    hashes = {}
    for key, area, seed, name in TABLES:
        oid = pins.pop(str(ROOT / name))
        data = (dev/key).read_bytes() if dev else check_output(['git', 'show', oid])
        hashes[key] = sha256(data).hexdigest()
        header, *lines = data.decode('ascii').splitlines()
        mode = 0 if area == 'dispatch' else 1 if area in ('fresh', 'shared') else 2
        require(header == HEAD[mode] and len(lines) == [70, 120, 2976][mode], 'size or header')
        rng = Random(seed)
        order = list(product(WORK, ADAPTERS))
        for i, line in enumerate(lines):
            row = line.split(',')
            if mode == 0:
                trial, slot = divmod(i, 10)
                if not slot:
                    shuffle(rng, order)
                w, p = order[slot]
                require(row[:5] == [str(trial+1), str(slot+1), w, p, '524288'], 'dispatch')
                require(len(row) == 7 and int(row[-1]) == (sums if dev else sums[w]), 'checksum')
                values, pos = {w: int(row[5])}, trial+1
            else:
                batch, offset = divmod(i, 4 if mode == 1 else 124)
                if not offset:
                    order = PROFILES.copy()
                    shuffle(rng, order)
                slot, module = divmod(offset, 1 if mode == 1 else 31)
                p = order[slot]
                if mode == 1:
                    require(row[:3] == [str(batch), str(slot), p], 'process')
                    elapsed, inner, peak = map(int, row[3:])
                    values = {area+'.process': elapsed, area+'.jit': inner, area+'.rss': peak,
                              area+'.outside': elapsed-inner}
                    pos = batch
                else:
                    require(row[:-1] == [str(seed), str(batch), str(slot), p, str(module)], 'module')
                    values = {area+('.later' if module else '.first'): int(row[-1])}
                    pos = batch*31+module
            for group, value in values.items():
                require(value > 0, 'duration or RSS')
                db.execute('insert into obs values(?,?,?,?)', (group, p, '%s/%04d' % (key, pos), value))
    require(not pins, 'unconsumed')
    groups = {}
    for g, p in db.execute('select distinct g,p from obs'):
        basic, pairs = groups.setdefault(g, [{}, {}])
        basic[p] = summary(x for x, in db.execute('select v from obs where g=? and p=?', (g, p)))
        for b, in db.execute('select distinct p from obs where g=? and p>?', (g, p)):
            changes, signs = [], [[], [], []]
            for k, d in db.execute('''select a.k,a.v-z.v from obs a join obs z using(g,k)
                                   where a.g=? and a.p=? and z.p=? order by a.k''', (g, p, b)):
                changes.append(d)
                signs[0 if d < 0 else 1 if d == 0 else 2].append(k)
            pairs[p+'/'+b] = [summary(changes), signs]
    db.close()
    require(len(groups) == 14 and sum(len(x[1]) for x in groups.values()) == 92, 'group count')
    return dict(inputs=hashes, checksums=sums, groups=groups)


def same(a, b):
    return json.dumps(a, sort_keys=True) == json.dumps(b, sort_keys=True)


def controls(actual, expected):
    require(same(actual, expected), 'outcomes disagree')
    for label in ('missing', 'stale', 'wrong-profile', 'median', 'duplicate', 'sign', 'checksum'):
        bad = deepcopy(actual)
        basic, pairs = bad['groups']['fresh.process']
        stats, parts = pairs['cranelift-none/llvm-O0']
        members = next(x for x in parts if x)
        if label == 'missing':
            members.pop()
        elif label == 'stale':
            bad['inputs']['s'] = '0'*64
        elif label == 'wrong-profile':
            basic['unknown'] = basic.pop('llvm-O0')
        elif label == 'median':
            stats[3] += 1
        elif label == 'duplicate':
            members.append(members[0])
        elif label == 'sign':
            parts[(parts.index(members)+1) % 3].append(members.pop())
        else:
            bad['checksums'] = None
        require(not same(bad, expected), label)
        print('rejected', label)


def unique(items):
    require(len(dict(items)) == len(items), 'duplicate key')
    return dict(items)


if __name__ == '__main__':
    if len(sys.argv) != 3 or sys.argv[1] != 'registered':
        raise SystemExit('use registered FILE')
    controls(json.loads(Path(sys.argv[2]).read_bytes(), object_pairs_hook=unique), reconstruct())
