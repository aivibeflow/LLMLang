"""Construct terms for the affine cursor fragment of a byte equality scan.

The caller resolves the operations and their identities. This module does
not recognize source text or select a profile by function name.
"""
from dataclasses import dataclass
from .obligation_ir import MAX_INDEX, Obligation, Term, checked_index, require, upper_bound


@dataclass(frozen=True)
class Scan:
    equal: bool
    return_offset: int | None
    stride: int


def construct(scan, declarations):
    """Lower checked additions, a single read, an early return and loop tail."""
    require(tuple(d.sort for d in declarations) ==
            ("Int", "Int", "Int", "Array:BV8", "BV8", "Array:Bool", "Array:Int"),
            "unexpected observation slots")
    length, cursor, count, tape, needle, _, history = (
        Term("symbol", d.sort, atom=d.name) for d in declarations)
    require(type(scan.equal) is bool, "comparison required")
    zero = Term("int", "Int", atom=0)
    one = Term("int", "Int", atom=1)
    true = Term("bool", "Bool", atom=True)
    claims = []

    def boolean(op, *args):
        return Term(op, "Bool", args)

    def match(i):
        return boolean("eq", Term("select", "BV8", (tape, i)), needle)

    def recorded(array, i):
        return boolean("eq", Term("select", "Int", (array, i)), i)

    def prefix(array, n):
        j = Term("bound", "Int")
        return boolean("prefix", n, boolean("and", true, recorded(array, j), boolean("not", match(j))))

    def invariant(i, k, array):
        return boolean("and", boolean("le", zero, i), boolean("le", i, length),
                       boolean("eq", k, i), prefix(array, k))

    def claim(phase, guards, conclusion):
        claims.append((phase, boolean("and", true, *guards, boolean("not", conclusion))))

    def fits(index, guards):
        # Nonnegative by construction from u64 literals, guarded cursor and addition.
        # Keep the separate upper-bound claims in the ordinary generator's order.
        claim("usize", guards, upper_bound(index))

    def offset(amount, guards):
        require(type(amount) is int and 0 <= amount <= MAX_INDEX, "invalid usize literal")
        literal = Term("int", "Int", atom=amount)
        fits(literal, guards)
        result = Term("add", "Int", (cursor, literal))
        fits(result, guards)
        return result

    fits(zero, ())
    claim("init", (), invariant(zero, zero, history))
    head = invariant(cursor, count, history)
    active = boolean("lt", cursor, length)
    body = (head, active)
    claim("read", body, boolean("and", boolean("le", zero, cursor), active))
    updated = Term("store", history.sort, (history, count, cursor))
    after = Term("add", "Int", (count, one))
    test = match(cursor) if scan.equal else boolean("not", match(cursor))
    hit = (*body, test)
    pos = cursor if scan.return_offset is None else offset(scan.return_offset, hit)
    claim("return", hit, boolean("and", boolean("le", zero, pos), boolean("lt", pos, length),
                                 boolean("eq", after, Term("add", "Int", (pos, one))),
                                 recorded(updated, pos), match(pos), prefix(updated, pos)))
    miss = (*body, boolean("not", test))
    following = offset(scan.stride, miss)
    claim("preserve", miss, invariant(following, after, updated))
    claim("progress", miss, boolean("gt", following, cursor))
    claim("exit", (head, boolean("not", active)),
          boolean("and", boolean("eq", count, length), prefix(history, length)))
    q = Obligation(declarations, (checked_index(length),), boolean("or", *(t for _, t in claims)))
    q.symbols()
    return q, tuple(phase for phase, _ in claims)
