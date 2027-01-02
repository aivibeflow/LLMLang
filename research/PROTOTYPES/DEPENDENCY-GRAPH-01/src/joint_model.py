"""Exact, non-admitting valuation checks on retained v3 inspection envelopes.

The caller supplies the trusted archive, case and role separately. A match
only witnesses the typed violation for this assignment. There is no proof,
solver invocation, acceptance decision or claim about source equivalence.
"""
from dataclasses import dataclass
from hashlib import sha256
from operator import add, eq, gt, le, lt, mul, neg, not_, sub

from .obligation_ir import Array, UnsupportedConstruct
from .sequence_inspection import ARCHIVE, inspect


@dataclass(frozen=True)
class Candidate:
    encoded: bytes
    binding: bytes
    values: dict


@dataclass(frozen=True)
class Observation:
    status: str
    premises: tuple = ()
    violation: bool | None = None


class Missing(Exception):
    pass


class Invalid(Exception):
    pass


@dataclass(frozen=True)
class _Total:
    default: object
    cells: dict

    def read(self, index):
        return self.cells.get(index, self.default)

    def write(self, index, value):
        updated = self.cells.copy()
        updated[index] = value
        return _Total(self.default, updated)


def _scalar(sort, value):
    if value is None:
        raise Missing
    if type(value) is not {"Int": int, "Bool": bool, "BV8": bytes}[sort]:
        raise Invalid
    if sort == "BV8" and len(value) != 1:
        raise Invalid
    return value


def _value(sort, value):
    if value is None:
        raise Missing
    if not sort.startswith("Array:"):
        return _scalar(sort, value)
    if type(value) is not Array or type(value.cells) is not tuple:
        raise Invalid
    default = _scalar(sort[6:], value.default)
    cells = {}
    for pair in value.cells:
        if type(pair) is not tuple or len(pair) != 2:
            raise Invalid
        index, item = pair
        if type(index) is not int or index in cells:
            raise Invalid
        cells[index] = _scalar(sort[6:], item)
    return _Total(default, cells)


_OPS = {
    "add": add, "sub": sub, "mul": mul, "neg": neg,
    "eq": eq, "gt": gt, "le": le, "lt": lt, "not": not_,
    "and": lambda *xs: all(xs), "or": lambda *xs: any(xs),
    "implies": lambda a, b: not a or b,
    "ite": lambda c, a, b: a if c else b,
    "select": _Total.read, "store": _Total.write,
}


def _closed(term):
    return term.op != "bound" and all(map(_closed, term.args))


def _prefix(limit, body, env):
    """Partition [0, limit) by the only possible exceptions to constancy.

    Reads at j change only on explicit cells. For select(A,j) == j
    the integer default itself is another possible exception. Boolean
    combinations preserve constancy outside the union. No other bare j
    is supported. In particular, array expressions cannot depend on j.
    """
    exceptions = set()

    def partition(t):
        if _closed(t):
            return
        if t.op == "select" and t.args[1].op == "bound" and _closed(t.args[0]):
            array = _eval(t.args[0], env)
            exceptions.update(array.cells)
            if t.sort == "Int":
                exceptions.add(array.default)
            return
        if t.op == "eq" and any(a.op == "bound" for a in t.args):
            left, right = t.args
            other = right if left.op == "bound" else left
            if other.op != "select" or other.args[1].op != "bound":
                raise UnsupportedConstruct("unsupported index comparison")
            partition(other)
            return
        if t.op in ("and", "or", "not", "implies", "eq"):
            for child in t.args:
                partition(child)
            return
        raise UnsupportedConstruct("no exact prefix partition")

    partition(body)
    for index in exceptions:
        if 0 <= index < limit and not _eval(body, env, index):
            return False
    # At most len(exceptions) increments, even at the USize maximum.
    first = 0
    while first in exceptions:
        first += 1
    return first >= limit or _eval(body, env, first)


def _eval(term, env, index=None):
    op = term.op
    if op == "symbol":
        return env[term.atom]
    if op in ("int", "bool"):
        return term.atom
    if op == "bound":
        if index is None:
            raise UnsupportedConstruct("free binder")
        return index
    if op == "prefix":
        limit, body = term.args
        return _prefix(_eval(limit, env), body, env)
    if op not in _OPS:
        raise UnsupportedConstruct(op)
    return _OPS[op](*(_eval(t, env, index) for t in term.args))


def check(archive, case, role, candidate):
    """Replay identity first. Never infer a missing value or wrap an integer."""
    if candidate is None or archive is None:
        return Observation("missing")
    if type(candidate) is not Candidate:
        return Observation("invalid")
    if any(x is None for x in (candidate.encoded, candidate.binding, candidate.values)):
        return Observation("missing")
    if type(candidate.binding) is not bytes or type(candidate.encoded) is not bytes:
        return Observation("invalid")
    if any(x is None for x in (case, role)):
        return Observation("missing")
    if type(archive) is not bytes or type(case) is not str or type(role) is not str:
        return Observation("invalid")
    if sha256(archive).hexdigest() != ARCHIVE:
        return Observation("refused_envelope")
    try:
        query, expected = inspect(archive, case, role)
    except UnsupportedConstruct:
        return Observation("unsupported")
    # The expected bytes are reconstructed from the pinned archive, including
    # role, source, assumptions and ordered premises. Never parse untrusted IR.
    if candidate.encoded != query.encode() or candidate.binding != expected:
        return Observation("refused_envelope")
    values = candidate.values
    sorts = query.symbols()
    if type(values) is not dict or any(type(k) is not str for k in values) or values.keys() - sorts.keys():
        return Observation("invalid")
    try:
        env = {k: _value(sort, values.get(k)) for k, sort in sorts.items()}
        premises = tuple(_eval(p, env) for p in query.premises)
        violation = _eval(query.violation, env)
    except Missing:
        return Observation("missing")
    except Invalid:
        return Observation("invalid")
    except UnsupportedConstruct:
        return Observation("unsupported")
    if not all(premises):
        return Observation("premise_failed", premises, violation)
    return Observation("witness" if violation else "non_witness", premises, violation)
