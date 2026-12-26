"""External composition checks for the exact local preflight contracts.

These are conditional induction steps for a frozen plan. No loop syntax,
backend layout policy or verification authority is added to LLMLang.
"""
import z3 as z

MAX = 2**64-1
WORD = 2**32-1


def run():
    implications, examples = [], []

    def check(name, assumptions, conclusion, *, witness=False):
        solver = z.Solver()
        solver.set(timeout=5000)
        solver.add(*assumptions)
        assert solver.check() == z.sat, ("empty domain", name)
        solver.add(conclusion if witness else z.Not(conclusion))
        assert solver.check() == (z.sat if witness else z.unsat), name
        (examples if witness else implications).append(name)

    # Read the same immutable table in both passes. A valid plan retains
    # references to these exact slices, not just their sum or their count.
    fields, record = (
        z.Array("fields", z.IntSort(), z.IntSort()), z.Array("record", z.IntSort(), z.IntSort()))
    i, count, available, extent, used, total, at = z.Ints("i count available extent used total at")
    base = i*8
    step = [0 <= i, i < count, count <= 255, 0 <= available, available <= MAX,
            0 <= extent, extent <= MAX, 0 <= used, used <= i*(4+WORD)]
    check("count bound", [0 <= count, count <= 255], count*(4+WORD) <= MAX)
    check("descriptor guard", step, z.And(base+8 <= 2040,
          (base+8 <= available) == (base+7 < available)))
    step.append(base+8 <= available)
    octets = [fields[base+j] for j in range(8)]
    step.extend(z.And(0 <= b, b <= 255) for b in octets)

    def word(offset):
        return sum(octets[offset+j]*256**j for j in range(4))

    start, size = word(0), word(4)
    end = start+size
    following = used+4+size
    check("decode", step, z.And(0 <= start, start <= WORD, 0 <= size, size <= WORD, end <= MAX))
    measured = z.If(z.Or(end > extent, following > MAX), 0, following)
    check("measurement induction", step, z.And(following <= (i+1)*(4+WORD), following <= MAX,
          (measured > 0) == (end <= extent), z.Implies(measured > 0, measured == following)))
    check("invalid final field", step+[i == count-1], z.And(used > 0, measured == 0), witness=True)

    # Sum of the remaining widths is nonnegative. The two appends to private
    # scratch instantiate the existing bounded append rule at arbitrary at.
    replay = step + [end <= extent, following <= total, total <= MAX]
    previous = z.Array("previous", z.IntSort(), z.IntSort())
    header = z.If(z.And(used <= at, at < used+4), fields[base+4+at-used], previous[at])
    result = z.If(z.And(used+4 <= at, at < following), record[start+at-used-4], header)
    check("ordered writes", replay, z.And(
        4 <= total-used, size <= total-(used+4),
        z.Implies(at < used, result == previous[at]),
        z.Implies(z.And(used <= at, at < used+4),
                  z.And(base+4+at-used < available, result == fields[base+4+at-used])),
        z.Implies(z.And(used+4 <= at, at < following),
                  z.And(start+at-used-4 < extent, result == record[start+at-used-4])),
        z.Implies(following <= at, result == previous[at])))
    check("changed length between passes", replay+[total == following, size < WORD],
          size+1 > total-used-4, witness=True)
    check("changed slice despite equal length", replay+[size == 1, end < extent],
          record[start] != record[start+1], witness=True)

    prefix, capacity = z.Ints("prefix capacity")
    valid, layout, grant = z.Bools("valid layout grant")
    frame = [0 <= prefix, prefix <= capacity, capacity <= MAX, 0 <= total, total <= MAX]
    fits = z.And(prefix <= capacity, total <= capacity-prefix)
    ready = z.And(valid, fits, layout, grant)
    cursor = z.If(ready, prefix+total, prefix)
    scratch = z.Array("scratch", z.IntSort(), z.IntSort())
    visible = z.If(z.And(ready, prefix <= at, at < cursor), scratch[at-prefix], previous[at])
    check("single commit", frame, z.And(fits == (prefix+total <= capacity), cursor <= capacity,
          z.Implies(z.Not(ready), z.And(cursor == prefix, visible == previous[at])),
          z.Implies(at < prefix, visible == previous[at]),
          z.Implies(z.And(ready, prefix <= at, at < cursor), visible == scratch[at-prefix])))
    check("empty succeeds", frame+[total == 0, valid, layout, grant], z.And(ready, cursor == prefix))
    check("short", frame+[capacity+1 == prefix+total, valid, layout, grant], z.Not(ready))
    check("logical fit without layout", frame+[valid, fits], z.Not(layout), witness=True)
    check("layout without grant", frame+[valid, fits, layout, total > 0], z.Not(grant), witness=True)

    # Preserve three distinct observations. No encoding of this product
    # (resource refusal vs successful comparison) is assigned to a public API.
    key, content, expected = z.Ints("key content expected")
    matched = z.Bool("matched")
    lengths = [0 <= key, key <= MAX, 0 <= content, content <= MAX, 0 <= expected, expected <= MAX]
    size = 44+key+content
    representable = z.And(content <= MAX-44, key <= MAX-(content+44))
    check("material preflight", lengths, representable == (size <= MAX))
    check("material ordered", lengths+[representable], z.And(
        34 <= size, content <= size-34, 8 <= size-34-content,
        key <= size-42-content, size-42-content-key == 2))
    acquire = z.And(expected == 64, representable, layout, grant)
    denied = z.And(expected == 64, z.Not(acquire))
    positive = z.And(acquire, matched)
    negative = z.Or(expected != 64, z.And(acquire, z.Not(matched)))
    check("three outcomes", lengths, z.And(z.PbEq([(x, 1) for x in (positive, negative, denied)], 1),
          z.Implies(denied, z.Not(acquire)),
          z.Implies(acquire, z.And(positive == matched, negative == z.Not(matched)))))
    check("false masks denial", lengths+[expected == 64, representable, layout, z.Not(grant)],
          z.And(denied, z.Not(positive), z.Not(negative)), witness=True)
    check("zero length cannot encode denied frame", frame+[total == 0, valid, layout, grant],
          z.And(ready, cursor == prefix), witness=True)
    print(len(implications), "implications and", len(examples), "controls")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    run()
