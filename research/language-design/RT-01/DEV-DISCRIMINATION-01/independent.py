"""Reconstruct all public payment observations by integer arithmetic and finite minimization."""
import json
from itertools import product
from pathlib import Path
import sys

from payments import CASES


def split(xs, multiplier, divisor, total, reverse=False):
    order = range(len(xs)-1,-1,-1) if reverse else range(len(xs))
    ranks = sorted(order, key=lambda i: -(xs[i]*multiplier % divisor))
    parts = [v*multiplier//divisor for v in xs]
    for i in ranks[:total-sum(parts)]:
        parts[i] += 1
    return parts


def nearest(t, d):
    floor = t // d
    return min((floor, floor+1), key=lambda a: (abs(a*d-t), a % 2))


def derive(case, change):
    unit, qty, disc, n, d = case
    gross = [u*q for u,q in zip(unit,qty,strict=True)]
    cuts = split(gross,disc,sum(gross) or 1,disc,change == 'position')
    paid = [a-b for a,b in zip(gross,cuts)]
    if change == 'line':
        target = [nearest(v*n,d) for v in paid]
        total = sum(target)
    else:
        total = nearest(sum(paid)*n,d)
        choices = [range(v*n//d,(v*n+d-1)//d+1) for v in paid]
        target = list(min((r for r in product(*choices) if sum(r)==total),
                          key=lambda r: (sum(abs(x*d-y*n) for x,y in zip(r,paid)),tuple(-x for x in r))))
    refunds = []
    for t,q in zip(target,qty):
        base, carry = divmod(t,q)
        residual = 0
        credits = []
        for _ in range(q):
            extra,residual = divmod(residual+carry,q)
            credits.append(base if change=='increment' else base+extra)
        refunds.append(credits)
    return [cuts,paid,total,target,refunds]


def audit(lines):
    changes = ['none','position','line','increment']
    if len(lines) != len(CASES)*4:
        raise ValueError('roster')
    hits = {m: [] for m in changes[1:]}
    for i, case in enumerate(CASES):
        required = derive(case,'none')
        for j, m in enumerate(changes):
            expected = derive(case,m)
            if lines[4*i+j] != json.dumps([case,m,expected]):
                raise ValueError((i,m))
            if expected != required:
                hits[m].append(i+1)
    return hits


if __name__ == '__main__':
    print(json.dumps(audit(Path(sys.argv[1]).read_text().splitlines())))
