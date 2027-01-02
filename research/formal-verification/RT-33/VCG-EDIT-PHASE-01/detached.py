"""Independent arithmetic projections. No use of emitted Boogie or daemon cache."""
import gzip
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
from time import perf_counter_ns as now

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / 'VCG-FAMILY-MATRIX-01'))
import matrix


def project():
    # Shift signed scalar results by one to keep the universal encoder unsigned.
    for i, (n, bound) in enumerate([(7, 0), (7, 0), (7, -1), (7, 1), (8, 0), (-1, -1), (-1, 0)], 1):
        yield 'body'+str(i), n+1, n+1, 'x == 5 + 2 + 1' if i == 2 else f'x == {n+1}'
        yield 'refine'+str(i), n+1, n+1, f'x >= {bound+1}'
        if i < 7:
            yield 'consumer'+str(i), bound+1, 2**31, 'x >= 1'
    for shape in ('embedded', 'parent'):
        # On this exact pair of half-lines intersection iff zero suffices.
        yield shape+'good', 0, 0, 'x >= 0'
        yield shape+'bad', 0, 0, 'x < 0'
    for key, step in [('down', 1), ('still', 0)]:
        yield key+'rank', 1, 3, f'x - {step} < x'
        yield key+'post', 3, 3, f'x - {step} - {step} - {step} == 0'


def main():
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    z3 = shutil.which('z3')
    bundle = Path(os.environ['WHY3_BUNDLE'])
    tools = [z3, matrix.WHY, bundle/'root/usr/bin/why3', os.environ['WHY3CONFIG'],
             bundle/'proot/usr/bin/proot', matrix.__file__, __file__]
    rows = []
    with tempfile.TemporaryDirectory() as directory:
        for key, lo, hi, predicate in project():
            for route, args in [('why3', [matrix.WHY, 'prove', '-P', 'Z3,4.13.3,', '--json', 'vc.mlw']),
                                ('z3', [z3, 'vc.smt2'])]:
                for phase in ['first', 'repeat']:
                    start = now()
                    goal = matrix.generate(dict(lo=lo, hi=hi, predicate=predicate))
                    gen = now()
                    wire = matrix.encode(goal, route)
                    enc = now()
                    (Path(directory)/args[-1]).write_text(wire)
                    result = matrix.command(args, directory)
                    result.update(total_ns=now()-start, generation_ns=gen-start, encoding_ns=enc-gen,
                                  wire=wire, key=key, phase=phase, route=route)
                    rows.append(result)
    data = dict(cpu=cpu, tools={str(p): matrix.digest(p) for p in tools}, rows=rows)
    Path(sys.argv[1]).write_bytes(gzip.compress(json.dumps(data).encode(), mtime=0))


if __name__ == '__main__':
    main()
