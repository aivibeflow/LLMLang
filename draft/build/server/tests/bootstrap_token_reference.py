"""Independently encode the exact bootstrap scanner's canonical BodyHash."""

from bootstrap_decimal_reference import arithmetic, binding, compare, index, integer, local, logical, return_value, write_local
from bootstrap_length_reference import fingerprint


def scanner_hash():
    input_bytes, start, token, length, at, count, end, word_end = map(binding, range(8))
    one = integer(1)
    rejected = return_value(arithmetic("add", length, one))
    after = arithmetic("add", at, count)
    window = dict(kind="range_slice", base=input_bytes, start=at, end=after)
    invalid = logical("logical_or", compare("greater", at, length),
                      compare("greater", count, arithmetic("subtract", length, at)))
    invalid = logical("logical_or", invalid, compare("not_equal", window, token))

    def guarded(condition, *statements):
        return dict(kind="if", condition=condition, then_branch=list(statements), else_branch=[])

    def choice(scrutinee, ranges, matched, fallback):
        return dict(kind="match", scrutinee=scrutinee, arms=[
            dict(pattern=dict(kind="byte_ranges", ranges=[dict(start=low, end=high) for low, high in ranges]),
                 statements=list(matched)),
            dict(pattern=dict(kind="wildcard"), statements=list(fallback)),
        ])

    def whitespace(byte):
        return compare("equal", index(input_bytes, at), integer(byte, "u8"))

    skipped = whitespace(32)
    for byte in (9, 13, 10):
        skipped = logical("logical_or", skipped, whitespace(byte))

    word = ((97, 122), (65, 90), (48, 57), (95, 95))
    joined = 1 << 31

    def boolean(value):
        return dict(kind="temp_let", id=joined, ty="bool", initializer=dict(kind="bool", value=value))

    return fingerprint(
        ["Sequence<U8>", "usize", "Sequence<U8>"], "usize",
        local(3, "usize", dict(kind="slice_len", operand=input_bytes)),
        local(4, "usize", start),
        dict(kind="while", condition=logical("logical_and", compare("less", at, length), skipped),
             measure=dict(counter=4, bound=length, direction="increment_to_bound"),
             body=[write_local(4, arithmetic("add", at, one))]),
        local(5, "usize", dict(kind="slice_len", operand=token)),
        guarded(invalid, rejected),
        local(6, "usize", after),
        guarded(
            logical("logical_and", compare("greater", count, integer(0)), compare("less", end, length)),
            choice(index(token, arithmetic("subtract", count, one)), word, (boolean(True),), (boolean(False),)),
            local(7, "bool", binding(joined)),
            guarded(word_end, choice(index(input_bytes, end), (*word, (128, 255)), (rejected,), ())),
        ),
        return_value(end),
    )


if __name__ == "__main__":
    print(scanner_hash())
