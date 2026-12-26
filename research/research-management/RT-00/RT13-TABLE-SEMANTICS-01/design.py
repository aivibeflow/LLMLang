"""Input design only. No outcomes or summarization."""
from itertools import product
from pathlib import Path
from random import Random
from subprocess import check_output

BASE = '6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9'
ROOT = Path('research/compiler-and-translation/RT-13')
RUNTIME = ROOT.parent / 'RT-30/SHARED-C-RUNTIME-01'
HERE = Path(__file__).resolve().parent
PROFILES = ['llvm-O0', 'llvm-O3', 'cranelift-none', 'cranelift-speed']
ADAPTERS = ['native-runtime', 'c', 'cpp', 'go', 'rust']
WORK = ['all-success', 'mixed-status']
HEAD = ['trial,order,workload,adapter,calls,elapsed_ns,checksum',
        'batch,position,profile,process_ns,jit_ns,child_peak_kib',
        'seed,batch,position,profile,sample,elapsed_ns']
# table ID, population, seed, input
TABLES = [('d', 'dispatch', 316, 'DISPATCH-TIMING-01/samples.csv')]
for seed in (37, 75):
    TABLES.append((f'f{seed}', 'fresh', seed, f'JIT-FRESH-PROCESS-01/evidence/run-{seed}/samples.csv'))
for label, seeds in [('builds-paused', (20261125, 31261125)), ('concurrent', (20261124, 31261124))]:
    for seed in seeds:
        TABLES.append((f'm{seed}', label, seed,
                       f'JIT-MATERIALIZATION-01/evidence/{label}/run-{seed}/samples.csv'))
TABLES.append(('s', 'shared', 37, 'SHARED-LLVM-MODES-01/jit-fresh-process/samples.csv'))


def roster(key, seed):
    rng = Random(seed)
    if key == 'd':
        order = list(product(WORK, ADAPTERS))
        for trial in range(1, 8):
            rng.shuffle(order)
            for position, (work, adapter) in enumerate(order, 1):
                yield (trial, position, work, adapter, 524288)
    else:
        modules = key.startswith('m')
        for batch in range(24 if modules else 30):
            order = PROFILES.copy()
            rng.shuffle(order)
            for position, name in enumerate(order):
                if modules:
                    for index in range(31):
                        yield (seed, batch, position, name, index)
                else:
                    yield (batch, position, name)


def inputs(dev):
    for key, population, seed, path in TABLES:
        if dev:
            data = (dev / key).read_bytes()
        else:
            data = check_output(['git', 'cat-file', 'blob', BASE + ':' + str(ROOT / path)])
        yield key, population, seed, data


if __name__ == '__main__':
    import json
    import sys
    sys.path.insert(0, str(HERE.parent / 'ARCHIVE-SEMANTICS-01'))
    from partition import queues
    files = queues()['compiler-and-translation/RT-13', 'table']
    if set(p for p, _, _ in files) != {str(ROOT / path) for *_, path in TABLES}:
        raise ValueError('queue drift')
    print(json.dumps(files, indent=2))
