"""Tiny off-path integer certificates for the exact registered fragments."""
import gzip
import json
import sys
from pathlib import Path
from time import perf_counter_ns as clock

from detached import project, matrix

HERE = Path(__file__).resolve().parent


def check(goal, proof):
    # Check a complete integer partition or an explicit finite trace.
    key, lo, hi, formula = goal
    assert proof['input'] == list(goal)
    points = proof['points']
    assert points and all(type(x) is int for x in points)
    if key.endswith('rank'):
        delta = {'downrank': 1, 'stillrank': 0}[key]
        assert (lo, hi, formula) == (1, 3, f'x - {delta} < x')
        assert points[0] == 3 and len(points) <= 4
        for x, y in zip(points, points[1:]):
            assert 0 < x <= 3 and x == y + delta and y >= 0
        assert points[-1] == 0 or points[-1] in points[:-1]
        valid = points[-1] == 0
    elif key.startswith('consumer'):
        # Only x >= 1 on [lo, 2^31]. Split at the unique truth change.
        assert formula == 'x >= 1' and hi == 2**31 and 0 <= lo <= 2
        assert points == ([0, 1, hi] if lo == 0 else [lo, hi])
        valid = all(x - 1 >= 0 for x in points)
    else:
        assert lo == hi and points == [lo]
        if key.startswith('body'):
            assert formula in ('x == 5 + 2 + 1', 'x == 0', 'x == 8', 'x == 9')
            valid = lo == sum(map(int, formula[5:].split(' + ')))
        elif key.startswith('refine'):
            assert formula in ('x >= 0', 'x >= 1', 'x >= 2')
            valid = lo >= int(formula[-1])
        elif key.endswith('post'):
            assert lo == 3
            d = int(key == 'downpost')
            assert formula == 'x' + f' - {d}' * 3 + ' == 0'
            valid = lo == 3*d
        else:
            assert lo == 0 and formula in ('x < 0', 'x >= 0')
            # Intersect base [0, MAX] with either [MIN,-1] or [0, MAX].
            valid = min(2**63-1, -1 if formula == 'x < 0' else 2**63-1) >= 0
    assert proof['valid'] is valid
    return valid


def produce(goal):
    key, lo, hi, predicate = goal
    if key.endswith('rank'):
        points = [3]
        step = int(predicate.split()[2])
        while points[-1] and points[-1] not in points[:-1]:
            points.append(points[-1]-step)
    else:
        points = sorted({lo, max(lo, min(hi, 1)), hi})
    # Bounded, registered Python expressions only. No evaluation of archive inputs.
    valid = all(eval(predicate, {'__builtins__': {}}, {'x': x}) for x in points if lo <= x <= hi)
    return dict(input=list(goal), points=points, valid=valid)


def main():
    data = []
    for i in range(28):
        cached = None
        for phase in ('construct', 'reuse'):
            start = clock()
            goal = list(project())[i]
            gen = clock()
            if cached is None:
                proof = produce(goal)
                solved = clock()
                cached = json.dumps(proof)
            else:
                solved = None
            encoded = clock()
            check(goal, json.loads(cached))
            end = clock()
            data.append(dict(phase=phase, wire=cached, generation_ns=gen-start,
                             solve_ns=solved-gen if solved else None,
                             encoding_ns=encoded-solved if solved else None,
                             check_ns=end-encoded, total_ns=end-start))
    Path(sys.argv[1]).write_text(json.dumps(data, indent=1)+'\n')


if __name__ == '__main__':
    main()
