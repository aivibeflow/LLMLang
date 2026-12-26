"""Pure conditional descriptor model. No runtime code or authority reads this module."""
from z3 import (And, BitVec, BitVecVal, Bool, BoolVal, Extract, If, Implies, Int,
                Not, Or, SignExt, Solver, ZeroExt, get_version_string, sat, unsat)

# Number, exact kernel parameter types, register extension in the proposed wrapper.
TAILS = {
    "dup": (32, ["U32"]),
    "dup3": (292, ["U32", "U32", "I32"]),
    "fsync": (74, ["U32"]),
    "ftruncate": (77, ["U32", "I64"]),
    "fchmod": (91, ["U32", "U16"]),
}


def prove(name, ast, entry, *, scalar_only=False):
    number, types = TAILS[name]
    assert (entry["syscall"], entry["number"]) == (name, number)
    descriptor = name in ("dup", "dup3")
    maximum = 2147483647 if descriptor else 0
    assert entry["outcome"] == dict(kind="value_range", can_fail=True, min_success=0,
                                    max_success=maximum, meaning="file_descriptor" if descriptor else "status")
    assert ast["body"]["parameters"] == [t.lower() for t in types]
    statement, = ast["body"]["statements"]
    call = statement["value"]
    operands = call["signature"]["abi_operands"]
    assert len(operands) == len(call["arguments"]) == 7
    inputs = [BitVec("arg"+str(i), int(t[1:])) for i, t in enumerate(types)]
    expected = [BitVecVal(number, 64)]
    for t, x in zip(types, inputs):
        extend = SignExt if t == "I32" else ZeroExt
        expected.append(extend(64-x.size(), x))
    expected.extend([BitVecVal(0, 64)] * (7-len(expected)))
    words = []
    for operand, arg in zip(operands, call["arguments"]):
        if arg["kind"] == "integer":
            assert operand == {"kind": "word"} and arg["ty"] == "usize"
            words.append(BitVecVal(int(arg["value"]), 64))
        else:
            assert arg["kind"] == "binding"
            x = inputs[arg["id"]]
            word = {"word": lambda: x, "sign_extend_i32": lambda: SignExt(32, x),
                    "zero_extend_u32": lambda: ZeroExt(32, x), "zero_extend_u16": lambda: ZeroExt(48, x)}
            words.append(word[operand["kind"]]())
    checks = []

    def check(label, formula, verdict=unsat):
        solver = Solver()
        solver.set(timeout=10000)
        solver.add(formula)
        if solver.check() != verdict:
            raise ValueError(f"{name}: {label} did not give {verdict}")
        checks.append([label, str(verdict)])

    check("registers", Or([x != y for x, y in zip(words, expected)]))
    if name == "dup3":
        check("wrong_sign", words[3] != ZeroExt(32, inputs[2]), sat)
        check("swapped", words[1] != words[2], sat)
    if name == "ftruncate":
        check("truncated_length", words[2] != ZeroExt(32, Extract(31, 0, inputs[1])), sat)
    if name == "fchmod":
        mode = BitVec("caller_mode", 32)
        check("mode_mask", (mode & 0o7777) != (ZeroExt(16, Extract(15, 0, mode)) & 0o7777))
        check("mode_not_lossless", mode != ZeroExt(16, Extract(15, 0, mode)), sat)

    # Input is one ordinary user-visible raw word. Assume no interleaving
    # writes to the current errno slot. Descriptor tokens are modeled separately below.
    raw, prior = BitVec("raw", 64), BitVec("errno", 32)
    failed = And(raw >= -4095, raw < 0)
    success = And(raw >= 0, raw <= maximum)
    domain = Or(failed, success)
    result = If(failed, BitVecVal(-1, 32), Extract(31, 0, raw))
    after = If(failed, Extract(31, 0, -raw), prior)
    check("failure_reachable", And(domain, failed), sat)
    check("success_reachable", And(domain, success), sat)
    check("narrow", And(domain, Not(failed), SignExt(32, result) != raw))
    check("failure", And(domain, failed, Or(result != -1, after < 1, after > 4095,
                                           SignExt(32, after) != -raw)))
    check("success_errno", And(success, after != prior))
    check("bad_errno_boundary", And(failed, raw == -4095, Not(raw > -4095)), sat)
    check("truncated_success", And(success, SignExt(16, Extract(15, 0, result)) != result),
          sat if descriptor else unsat)
    check("wrong_sign_errno", And(failed, after != Extract(31, 0, raw)), sat)
    check("clobbered_errno", And(success, after != 0), sat)
    check("no_domain", And(Not(failed), SignExt(32, result) != raw), sat)
    check("negation_overflow", And(raw < 0, -raw == raw), sat)

    if scalar_only:
        return checks

    # Model the caller's token map at an arbitrary slot, separately from
    # shared open file descriptions. No claim of rollback for file data.
    slot, src = BitVec("slot", 64), words[1]
    target = raw
    old, new = Int("old_token"), Int("fresh_token")
    occupied = Bool("occupied")
    duplicate = BoolVal(descriptor)
    at_dest = And(duplicate, success, slot == target)
    pre = And(domain, Implies(And(duplicate, success), And(src != target, target >= 0)),
              Implies(And(BoolVal(name == "dup3"), success), And(target == words[2],
                      Or(words[3] == 0, words[3] == 0o2000000))),
              Implies(And(at_dest, BoolVal(name == "dup")), Not(occupied)),
              Implies(And(occupied, at_dest), new != old))
    token = If(at_dest, new, old)
    live = Or(occupied, at_dest)
    retired = And(at_dest, occupied)
    check("token_frame", And(pre, Or(failed, slot == src, Not(duplicate), slot != target),
                             Or(token != old, live != occupied, retired)))
    if descriptor:
        check("new_slot_reachable", And(pre, at_dest), sat)
        check("new_slot", And(pre, at_dest, Or(Not(live), token != new)))
        check("source_alias", And(domain, success, slot == src, at_dest, new != old, token != old), sat)
    if name == "dup3":
        check("wrong_destination", And(pre, success, target != words[2]))
        check("replacement_possible", And(pre, at_dest, occupied), sat)
        # Drop the fresh-token requirement only. Reusing the integer fd
        # as identity can leave the displaced owner apparently valid.
        check("stale_owner", And(domain, at_dest, occupied, src != target, target == words[2],
                                 words[3] == 0, new == old, token == old), sat)
        check("retire", And(pre, at_dest, occupied, Or(Not(retired), token == old)))
    return checks


def run(rows):
    assert rows.keys() == TAILS.keys()
    return dict(solver=get_version_string(), checks={n: prove(n, *v) for n, v in rows.items()})
