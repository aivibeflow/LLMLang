"""Independently encode the archived bounded LZ4 block decoder."""

from bootstrap_decimal_reference import arithmetic, binding, cast, compare, guard, index, integer, local, logical, return_value
from bootstrap_length_reference import fingerprint
from bootstrap_projector_reference import counted, store, store_at

SHARED = "Sequence<U8>"
EXCLUSIVE = "MutSequence<U8>"


def body_hash():
    """Keep literal and match extents, evolving-output reads, and exact completion."""
    (block, output, input_len, output_len, cursor, written, matched,
     token, literals, literal_extra, literal, distance, length, match_extra, copied) = map(binding, range(15))

    def yes(value):
        return dict(kind="bool", value=value)

    def size(operand):
        return dict(kind="slice_len", operand=operand)

    def either(left, right):
        return logical("logical_or", left, right)

    def both(left, right):
        return logical("logical_and", left, right)

    def invert(operand):
        return dict(kind="logical_not", operand=operand)

    def add(left, right):
        return arithmetic("add", left, right)

    def difference(left, right):
        return arithmetic("subtract", left, right)

    def increment(identifier, amount=1):
        return store(identifier, add(binding(identifier), integer(amount)))

    def to_index(operand, source="u8"):
        return dict(kind="integer_conversion", source=source, target="usize", mode="proof", operand=operand)

    def shift(operand, count, left=False):
        return dict(kind="word_shift", left_shift=left, operand=operand, count=count)

    def byte(at):
        return index(block, at)

    def out_of_range(operand, limit):
        return either(compare("equal", operand, integer(0)), compare("greater", operand, integer(limit)))

    reject = return_value(yes(False))
    stop = dict(kind="break")
    no_more_input = compare("equal", cursor, input_len)
    input_left = difference(input_len, cursor)
    output_left = difference(output_len, written)

    def extensions(identifier, extra_id):
        extra = binding(extra_id)
        return dict(kind="loop", body=[
            guard(no_more_input, reject),
            local(extra_id, "usize", to_index(byte(cursor))), increment(4),
            store(identifier, add(binding(identifier), extra)),
            guard(compare("greater", binding(identifier), output_left), reject),
            guard(compare("not_equal", extra, integer(255)), stop),
        ])

    little_endian = logical("bitwise_or", cast("u8", "u64", byte(cursor)),
                            shift(cast("u8", "u64", byte(add(cursor, integer(1)))), 8, left=True))
    complete = return_value(both(compare("equal", written, output_len),
                                 either(invert(matched), compare("greater_or_equal", literals, integer(5)))))
    match_nibble = logical("bitwise_and", token, integer(15, "u8"))
    return fingerprint(
        [SHARED, EXCLUSIVE], "bool",
        local(2, "usize", size(block)), local(3, "usize", size(output)),
        guard(either(either(out_of_range(input_len, 1052704), compare("equal", output_len, integer(0))),
                     compare("greater", output_len, integer(1048576))), reject),
        local(4, "usize", integer(0)), local(5, "usize", integer(0)), local(6, "bool", yes(False)),
        dict(kind="loop", body=[
            guard(invert(compare("less", cursor, input_len)), stop),
            local(7, "u8", byte(cursor)), increment(4),
            local(8, "usize", to_index(shift(token, 4))),
            guard(compare("equal", literals, integer(15)), extensions(8, 9)),
            guard(either(compare("greater", literals, input_left), compare("greater", literals, output_left)), reject),
            local(10, "usize", integer(0)),
            counted(10, literals, store_at(1, written, byte(cursor)), increment(4), increment(5)),
            guard(no_more_input, complete),
            guard(either(compare("less", input_left, integer(2)), compare("less", output_left, integer(12))), reject),
            local(11, "usize", to_index(little_endian, "u64")), increment(4, 2),
            guard(either(compare("equal", distance, integer(0)), compare("greater", distance, written)), reject),
            local(12, "usize", add(to_index(match_nibble), integer(4))),
            guard(compare("equal", length, integer(19)), extensions(12, 13)),
            guard(compare("greater", length, output_left), reject),
            local(14, "usize", integer(0)),
            counted(14, length, store_at(1, written, index(output, difference(written, distance))), increment(5)),
            store(6, yes(True)),
        ]),
        reject,
    )


if __name__ == "__main__":
    print(body_hash())
