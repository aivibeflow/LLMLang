"""Public composition probes. Inputs are helper-level, not all realizable as a T15 checkout."""
import json
from pathlib import Path
import runpy
import sys

RT = Path(__file__).resolve().parents[1]
# (unit prices, quantities, admitted helper discount, rate numerator, denominator)
CASES = [
    ([17,17], [3,3], 1, 1, 2),
    ([13,13,13], [2,2,2], 2, 3, 2),
    ([37,1], [5,4], 7, 2, 3),
    ([0,0], [2,3], 0, 1, 7),
    ([7,11], [3,1], 32, 1, 1),
    ([101,103,107], [4,3,2], 18, 7, 4),
    ([1999,2000], [9,11], 231, 997, 997),
    ([2000], [20], 0, 1000, 1),
    ([1,1,1,1], [1,1,1,2], 0, 1, 2),
    ([7,7,3], [3,3,3], 2, 1, 2),
]


def observed(case, mutation):
    unit, qty, discount, n, d = case
    gross = [u*q for u,q in zip(unit, qty, strict=True)]
    if mutation == 'position':
        cuts = allocate(gross[::-1], discount)[::-1]
    else:
        cuts = allocate(gross, discount)
    paid = [g-c for g,c in zip(gross,cuts)]
    total, *targets = convert(paid,n,d)
    if mutation == 'line':
        targets = [convert([v],n,d)[0] for v in paid]
        total = sum(targets)
    refunds = []
    for v,q in zip(targets,qty):
        refunds.append([credit(v,1,q) if mutation == 'increment' else
                        credit(v,i,q)-credit(v,i-1,q) for i in range(1,q+1)])
    return [cuts, paid, total, targets, refunds]


if __name__ == '__main__':
    allocate = runpy.run_path(str(RT / 'T17-DISCOUNT-ALLOCATION-01/run.py'))['allocations']
    convert = runpy.run_path(str(RT / 'T18-CURRENCY-SETTLEMENT-01/run.py'))['oracle']
    credit = runpy.run_path(str(RT / 'T16-PARTIAL-REFUND-01/run.py'))['entitlement']
    with Path(sys.argv[1]).open('x') as f:
        for case in CASES:
            for m in ['none','position','line','increment']:
                print(json.dumps([case,m,observed(case,m)]), file=f)
