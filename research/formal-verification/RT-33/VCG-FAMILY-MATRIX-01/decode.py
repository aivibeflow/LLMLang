"""Evaluate the three tiny printed fragments without importing the generator."""
import operator
import re

BINARY = {
    '=': operator.eq, '==': operator.eq, '<>': operator.ne, '!=': operator.ne,
    'distinct': operator.ne, '+': operator.add, '-': operator.sub,
    '<': operator.lt, '>': operator.gt, '<=': operator.le, '>=': operator.ge,
    'or': operator.or_, '||': operator.or_, '\\/': operator.or_,
}


def failures(route, wire, lo, hi):
    bounds = {
        'z3': (f'(declare-const x Int)\n(assert (<= {lo} x))\n(assert (<= x {hi}))\n(assert (not ',
               '))\n(check-sat)\n'),
        'why3': (f'module Case\n use int.Int\n goal Claim: forall x:int. {lo} <= x /\\ x <= {hi} -> ',
                 '\nend\n'),
        'boogie': (f'procedure Main(x:int) requires {lo} <= x && x <= {hi};\n{{ assert ', '; }\n'),
    }
    prefix, suffix = bounds[route]
    assert wire.startswith(prefix) and wire.endswith(suffix)
    tokens = re.findall(r'[()]|[^()\s]+', wire[len(prefix):-len(suffix)])

    def evaluate(x):
        stream = iter(tokens)

        def read(token):
            if token != '(':
                return x if token == 'x' else int(token)
            first = next(stream)
            if first in ('ite', 'if'):
                guard = read(next(stream))
                if first == 'if':
                    assert next(stream) == 'then'
                yes = read(next(stream))
                if first == 'if':
                    assert next(stream) == 'else'
                no = read(next(stream))
                result = yes if guard else no
            else:
                if route == 'z3':
                    op, left = first, read(next(stream))
                else:
                    left, op = read(first), next(stream)
                result = BINARY[op](left, read(next(stream)))
            assert next(stream) == ')'
            return result

        value = read(next(stream))
        assert type(value) is bool and next(stream, None) is None
        return value

    return [x for x in range(lo, hi+1) if not evaluate(x)]
