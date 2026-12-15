"""Independently encode the U018 framing byte comparator."""

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, index, integer, local, return_value
from bootstrap_length_reference import fingerprint


def comparator_hash():
    left, right, a_length, b_length, length, at = map(binding, range(6))
    temporary = 1 << 31
    shorter = compare("less", a_length, b_length)
    longer = compare("greater", a_length, b_length)
    word = lambda value: return_value(integer(value, "i32"))
    join = lambda value: dict(kind="temp_let", id=temporary, ty="usize", initializer=value)
    load_a, load_b = index(left, at), index(right, at)
    return fingerprint(
        ["Sequence<U8>", "Sequence<U8>"], "i32",
        local(2, "usize", dict(kind="slice_len", operand=left)),
        local(3, "usize", dict(kind="slice_len", operand=right)),
        dict(kind="if", condition=shorter, then_branch=[join(a_length)], else_branch=[join(b_length)]),
        local(4, "usize", binding(temporary)),
        local(5, "usize", integer(0)),
        dict(kind="while", condition=compare("less", at, length),
             measure=dict(counter=5, bound=length, direction="increment_to_bound"),
             body=[guard(compare("less", load_a, load_b), word(-1)),
                   guard(compare("greater", load_a, load_b), word(1)),
                   dict(kind="assign", place=dict(kind="local", id=5),
                        value=arithmetic("add", at, integer(1)))]),
        dict(kind="if", condition=shorter, then_branch=[word(-1)],
             else_branch=[dict(kind="if", condition=longer, then_branch=[word(1)], else_branch=[word(0)])]),
    )


if __name__ == "__main__":
    print("9923e5d4", comparator_hash())
