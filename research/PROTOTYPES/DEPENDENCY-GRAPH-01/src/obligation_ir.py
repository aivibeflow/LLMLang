"""Non-admitting v3 observations using the common relational Term grammar."""
from dataclasses import dataclass
import json
import operator
import re
from .qf_lia_ir import ARRAY_SORTS, Declaration, Term, SCALARS, UnsupportedConstruct, _term_to_wire, _validate_term

SCHEMA = "llmlang.relational-obligation/3"
SORTS = SCALARS + ARRAY_SORTS
MAX_INDEX = (1 << 64) - 1


def require(ok, why):
    if not ok:
        raise UnsupportedConstruct(why)


@dataclass(frozen=True)
class Obligation:
    declarations: tuple[Declaration, ...]
    premises: tuple[Term, ...]
    violation: Term

    def symbols(self):
        symbols = {}
        for d in self.declarations:
            require(type(d.name) is str and re.fullmatch(r"[a-zA-Z_][a-zA-Z_0-9]*", d.name)
                    and d.name not in symbols and d.sort in SORTS, "bad declaration")
            symbols[d.name] = d.sort
        for root in (*self.premises, self.violation):
            require(_validate_term(root, symbols, version=3) == "Bool", "non-Boolean root")
        return symbols

    def encode(self):
        data = [SCHEMA, list(self.symbols().items()), [_term_to_wire(t) for t in self.premises],
                "violation", _term_to_wire(self.violation)]
        return json.dumps(data, sort_keys=True, separators=(",", ":")).encode()


def decode(raw):
    """Accept only exact canonical bytes. Unknown fields and duplicate keys fail round trip."""
    require(type(raw) is bytes and len(raw) <= 1_000_000, "invalid observation size")

    def term(t, depth=0):
        require(depth <= 64 and type(t) is dict and type(t["args"]) is list
                and type(t["op"]) is str and type(t["sort"]) is str, "invalid term")
        return Term(t["op"], t["sort"], tuple(term(a, depth+1) for a in t["args"]), t["atom"])

    try:
        schema, declarations, premises, polarity, root = json.loads(raw)
        require(schema == SCHEMA and polarity == "violation", "unsupported envelope")
        q = Obligation(tuple(Declaration(*d) for d in declarations), tuple(map(term, premises)), term(root))
        require(q.encode() == raw, "noncanonical observation")
        return q
    except (KeyError, ValueError, TypeError, RecursionError) as error:
        raise UnsupportedConstruct("invalid observation") from error


def upper_bound(index):
    return Term("le", "Bool", (index, Term("int", "Int", atom=MAX_INDEX)))


def checked_index(index, length=None):
    """Construct a claim, never an assumption. Integer addition has no wrap."""
    zero = Term("int", "Int", atom=0)
    bounds = (Term("le", "Bool", (zero, index)), upper_bound(index))
    if length is not None:
        bounds += (Term("lt", "Bool", (index, length)), upper_bound(length))
    return Term("and", "Bool", bounds)


@dataclass(frozen=True)
class Array:
    default: object
    cells: tuple = ()


def interpret(q, env, budget=100_000):
    """Return premise values and violation separately. Exhaustion is unresolved."""
    symbols = q.symbols()
    require(symbols.keys() == env.keys(), "incomplete or extra valuation")

    def valid(sort, v):
        if sort.startswith("Array:"):
            return (type(v) is Array and valid(sort[6:], v.default)
                    and all(type(i) is int and valid(sort[6:], x) for i, x in v.cells))
        if sort == "BV8":
            return type(v) is bytes and len(v) == 1
        return type(v) is (int if sort == "Int" else bool)

    for name, sort in symbols.items():
        require(valid(sort, env[name]), "bad value sort")

    def value(t, j=None):
        nonlocal budget
        budget -= 1
        require(budget >= 0, "evaluation budget exhausted")
        op = t.op
        if op in ("bool", "int"):
            return t.atom
        if op == "symbol":
            return env[t.atom]
        if op == "bound":
            return j
        if op == "prefix":
            limit, body = t.args
            return all(value(body, k) for k in range(value(limit)))
        xs = [value(x, j) for x in t.args]
        if op == "and":
            return all(xs)
        if op == "or":
            return any(xs)
        if op == "not":
            return not xs[0]
        if op == "neg":
            return -xs[0]
        if op == "ite":
            return xs[1] if xs[0] else xs[2]
        a, b = xs[:2]
        if op == "store":
            return Array(a.default, a.cells + ((b, xs[2]),))
        if op == "select":
            return next((x for i, x in reversed(a.cells) if i == b), a.default)
        if op == "implies":
            return not a or b
        return getattr(operator, op)(a, b)

    return tuple(map(value, q.premises)), value(q.violation)
