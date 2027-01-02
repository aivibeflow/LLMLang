# Append to admission.py in the stronger build. Both pieces enter the checker digest.
from itertools import product as assignments

raw_validation = validate


def validate(subject, log):
    answers = raw_validation(subject, log)
    it = iter(answers)
    stack = [[]]
    for op, xs in subject['commands']:
        if op == 'push':
            stack.append([])
        elif op == 'pop':
            stack.pop()
        elif op == 'assert':
            stack[-1].append(xs)
        else:
            status, _ = next(it)
            if status == 'CANCELLED':
                status, _ = next(it)
            if status == 'UNKNOWN':
                continue
            active = sum(stack, []) + [[x] for x in xs]
            for vals in assignments([False, True], repeat=7):
                if all(any(vals[abs(x)-1] == (x>0) for x in clause) for clause in active):
                    require(status == 'SAT', 'countermodel')
                    break
            else:
                require(status == 'UNSAT', 'no valuation')
    require(next(it, None) is None, 'extra')
    return answers
