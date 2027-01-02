"""Reconstruct physical coordinates, receiver checksums and paired contrasts."""
from collections import defaultdict
import csv
import ctypes
from hashlib import sha256
import importlib.util
from itertools import combinations
import json
from pathlib import Path
from subprocess import check_call, check_output
import sys
import tempfile

from design import BASE, HEAD, ROOT, RUNTIME, inputs, roster


def native(dev):
    for name in ('runtime.h', 'runtime.c'):
        src = RUNTIME / name
        if src.read_bytes() != check_output(['git', 'show', BASE + ':' + str(src)]):
            raise ValueError(name)
    with tempfile.TemporaryDirectory() as tmp:
        target = Path(tmp) / 'receiver.so'
        check_call(['cc', '-std=c17', '-O2', '-shared', '-fPIC', RUNTIME / 'runtime.c', '-o', target])
        call = ctypes.CDLL(str(target)).rt_dispatch
        call.argtypes = [ctypes.c_uint32, ctypes.c_uint32, ctypes.c_int32, ctypes.c_uint32]
        call.restype = ctypes.c_uint64
        if dev:
            return call(0, 21, 2, 1)
        src = ROOT / 'DISPATCH-TIMING-01/run.py'
        spec = importlib.util.spec_from_file_location('dispatch', src)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return {w: sum(call(*x) for x in cases) * 2048 % 2**64
                for w, cases in module.profiles().items()}


def stats(values):
    seq = sorted(values)
    def tenth(i):
        q, r = divmod((len(seq)-1)*i, 10)
        return seq[q]*(10-r) + seq[min(q+1, len(seq)-1)]*r
    return [len(seq), *map(tenth, [0, 1, 5, 9, 10])]


def produce(dev=None):
    sums = native(dev)
    buckets = defaultdict(lambda: defaultdict(dict))
    pins = {}
    for key, pop, seed, data in inputs(dev):
        pins[key] = sha256(data).hexdigest()
        reader = csv.reader(data.decode().splitlines())
        index = 0 if key == 'd' else 2 if key.startswith('m') else 1
        if ','.join(next(reader)) != HEAD[index]:
            raise ValueError('schema')
        for row, expected in zip(reader, roster(key, seed), strict=True):
            if row[:len(expected)] != list(map(str, expected)):
                raise ValueError('schedule')
            vals = list(map(int, row[len(expected):]))
            if index == 0:
                trial, _, group, profile, _ = expected
                elapsed, digest = vals
                if digest != (sums if dev else sums[group]):
                    raise ValueError('checksum')
                fields = [(group, trial, elapsed)]
            elif index == 1:
                batch, _, profile = expected
                process, jit, rss = vals
                fields = [(pop + '.' + label, batch, value) for label, value in
                          zip(('process', 'jit', 'rss', 'outside'), (process, jit, rss, process-jit))]
            else:
                _, batch, _, profile, sample = expected
                elapsed, = vals
                fields = [(pop + ('.first' if sample == 0 else '.later'), batch*31+sample, elapsed)]
            for group, pos, value in fields:
                if value <= 0:
                    raise ValueError('nonpositive')
                buckets[group][profile][f'{key}/{pos:04d}'] = value
    result = dict(inputs=pins, checksums=sums, groups={})
    for group, profiles in buckets.items():
        contrasts = {}
        for a, b in combinations(sorted(profiles), 2):
            left, right = profiles[a], profiles[b]
            if left.keys() != right.keys():
                raise ValueError('unmatched')
            delta = {i: left[i]-right[i] for i in sorted(left)}
            partitions = [[i for i, v in delta.items() if (v > 0)-(v < 0) == s] for s in (-1, 0, 1)]
            contrasts[a + '/' + b] = [stats(delta.values()), partitions]
        result['groups'][group] = [{k: stats(v.values()) for k, v in profiles.items()}, contrasts]
    return result


if __name__ == '__main__':
    if sys.argv[1:] != ['registered']:
        raise SystemExit('use registered')
    print(json.dumps(produce(), sort_keys=True, separators=(',', ':')))
