"""Independently encode the shipped framing UTF-8 scanner's ordered checks."""

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, index, integer, local, logical, return_value
from bootstrap_length_reference import fingerprint
from bootstrap_prefix_reference import SLICE
from bootstrap_projector_reference import branch, counted, either, both, negate, plus_one, store


def scanner_body_hash():
    source, limit, cursor, lead, extra, first, end, trailing = map(binding, range(8))
    reject = return_value(dict(kind="bool", value=False))

    def byte_compare(operator, operand, value):
        return compare(operator, operand, integer(value, "u8"))

    def restriction(lead_byte, predicate, threshold):
        return both(byte_compare("equal", lead, lead_byte), byte_compare(predicate, first, threshold))

    lead_ranges = [(194, 223, 1), (224, 239, 2), (240, 244, 3)]
    widths = [
        dict(pattern=dict(kind="byte_ranges", ranges=[dict(start=low, end=high)]),
             statements=[store(4, integer(width))])
        for low, high, width in lead_ranges
    ]
    widths.append(dict(pattern=dict(kind="wildcard"), statements=[reject]))
    restricted = [
        restriction(224, "less", 160), restriction(237, "greater", 159),
        restriction(240, "less", 144), restriction(244, "greater", 143),
    ]
    return fingerprint(
        [SLICE], "bool",
        local(1, "usize", dict(kind="slice_len", operand=source)),
        local(2, "usize", integer(0)),
        dict(kind="loop", body=[
            branch(negate(compare("less", cursor, limit)), dict(kind="break")),
            local(3, "u8", index(source, cursor)),
            plus_one(2),
            branch(byte_compare("less_or_equal", lead, 127), dict(kind="continue")),
            local(4, "usize", integer(0)),
            dict(kind="match", scrutinee=lead, arms=widths),
            guard(compare("greater", extra, arithmetic("subtract", limit, cursor)), reject),
            local(5, "u8", index(source, cursor)),
            guard(logical("logical_or", either(*restricted[:2]), either(*restricted[2:])), reject),
            local(6, "usize", arithmetic("add", cursor, extra)),
            counted(2, end,
                    local(7, "u8", index(source, cursor)),
                    guard(either(byte_compare("less", trailing, 128),
                                 byte_compare("greater", trailing, 191)), reject)),
        ]),
        return_value(dict(kind="bool", value=True)),
    )


if __name__ == "__main__":
    print("a80b34f9", scanner_body_hash())
