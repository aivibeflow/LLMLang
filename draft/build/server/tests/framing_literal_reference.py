"""Encode the archived literal renderer from the wire and decimal operations."""

from functools import reduce

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, index, integer, local, logical, return_value
from bootstrap_length_reference import fingerprint
from bootstrap_prefix_reference import SLICE, VECTOR, literal, package_call
from bootstrap_projector_reference import byte_array, counted, plus_one, store, store_at


def body_hash():
    """Preserve the decode guard, unsigned magnitude and reverse digit writes."""
    payload, length, signed, scalar, cursor, byte, output, magnitude, digits, used = map(binding, range(10))

    def uint(value):
        return integer(value, "u64")

    def octet(value):
        return integer(value, "u8")

    def at(offset):
        return index(payload, integer(offset))

    def negate(value):
        return dict(kind="logical_not", operand=value)

    def and_(left, right):
        return logical("logical_and", left, right)

    def or_(left, right):
        return logical("logical_or", left, right)

    def above(value, limit):
        return compare("greater", value, limit)

    def equal(value, expected):
        return compare("equal", value, expected)

    def different(value, expected):
        return compare("not_equal", value, expected)

    def emit(operation, value):
        return dict(kind="discard", value=package_call(f"stdlib.{operation}", output, value))

    def append(data):
        return emit("extend_from_slice", literal(data))

    abort = return_value(package_call("stdlib.to_vec", literal(b"")))
    initial = reduce(or_, (
        compare("less", length, integer(6)), above(length, integer(10)), different(at(0), octet(10)),
        different(dict(kind="integer_conversion", source="u8", target="usize", mode="proof", operand=at(1)),
                  arithmetic("subtract", length, integer(2))),
        different(at(2), octet(8)),
    ))
    end = equal(arithmetic("add", cursor, integer(1)), length)
    malformed = or_(equal(end, compare("greater_or_equal", byte, octet(128))),
                    and_(and_(above(cursor, integer(5)), end), equal(byte, octet(0))))
    payload_bits = dict(kind="word_cast", source="u8", target="u64", operand=logical("bitwise_and", byte, octet(127)))
    count = dict(kind="integer_conversion", source="usize", target="u64", mode="proof",
                 operand=arithmetic("multiply", arithmetic("subtract", cursor, integer(5)), integer(7)))
    lane = dict(kind="dynamic_word_shift", left_shift=True, operand=payload_bits, count=count)
    digit = dict(kind="word_cast", source="u64", target="u8", operand=arithmetic("remainder", magnitude, uint(10)))
    return fingerprint(
        [SLICE], VECTOR,
        local(1, "usize", dict(kind="slice_len", operand=payload)),
        guard(initial, abort),
        local(2, "bool", and_(equal(at(3), octet(4)), equal(at(4), octet(24)))),
        guard(and_(negate(signed), or_(different(at(3), octet(7)), different(at(4), octet(32)))), abort),
        local(3, "u64", uint(0)),
        local(4, "usize", integer(5)),
        counted(4, length, local(5, "u8", index(payload, cursor)), guard(malformed, abort),
                store(3, logical("bitwise_or", scalar, lane))),
        guard(or_(and_(signed, above(scalar, uint(4294967295))),
                  and_(negate(signed), above(scalar, uint(65535)))), abort),
        local(6, VECTOR, package_call("stdlib.to_vec", literal(b'{"kind":"literal","type":"'))),
        dict(kind="if", condition=signed, then_branch=[append(b"I32")], else_branch=[append(b"U16")]),
        append(b'","value":"'),
        local(7, "u64", scalar),
        guard(signed, store(7, dict(kind="word_shift", left_shift=False, operand=scalar, count=1))),
        dict(kind="if", condition=and_(signed, different(logical("bitwise_and", scalar, uint(1)), uint(0))),
             then_branch=[emit("push_value", octet(45)), store(7, arithmetic("add", magnitude, uint(1)))],
             else_branch=[]),
        local(8, "[U8; 20]", byte_array(*[octet(0)] * 20)),
        local(9, "usize", integer(0)),
        dict(kind="loop", body=[
            store_at(8, used, arithmetic("add", octet(48), digit)), plus_one(9),
            store(7, arithmetic("divide", magnitude, uint(10))),
            guard(equal(magnitude, uint(0)), dict(kind="break")),
        ]),
        dict(kind="loop", body=[
            guard(equal(used, integer(0)), dict(kind="break")),
            store(9, arithmetic("subtract", used, integer(1))),
            local(10, "u8", index(digits, used)),
            emit("push_value", binding(10)),
        ]),
        append(b'"}'),
        return_value(output),
    )


if __name__ == "__main__":
    print(body_hash())
