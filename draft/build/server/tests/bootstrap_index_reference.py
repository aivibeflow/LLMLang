"""Independently encode the U018 guarded byte index helper."""

from bootstrap_decimal_reference import binding, compare, guard, index, integer, local, return_value
from bootstrap_length_reference import fingerprint


def conversion(source, target, operand):
    return dict(kind="integer_conversion", source=source, target=target, mode="proof", operand=operand)


def index_hash():
    data, offset, at = map(binding, range(3))
    failure = return_value(integer(-1, "i32"))
    return fingerprint(
        ["Sequence<U8>", "i32"], "i32",
        guard(compare("less", offset, integer(0, "i32")), failure),
        local(2, "usize", conversion("i32", "usize", offset)),
        guard(compare("greater_or_equal", at, dict(kind="slice_len", operand=data)), failure),
        return_value(conversion("u8", "i32", index(data, at))),
    )


if __name__ == "__main__":
    print("c9a88278", index_hash())
