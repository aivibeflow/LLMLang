"""Independently encode the U018 header, span reader, and pinned field call."""

from hashlib import sha256
import json

from bootstrap_decimal_reference import arithmetic, binding, cast, compare, guard, index, integer, local, logical, return_value

SLICE = "Sequence<U8>"
FIELD = "d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc"
CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"


def fingerprint(parameters, result, *statements):
    ast = dict(encoding_version=1, body=dict(parameters=parameters, result=result, statements=list(statements)))
    encoded = json.dumps(ast, sort_keys=True, separators=(",", ":")).encode()
    return sha256(b"llmlang-semantic-ast/v1\0" + encoded).hexdigest()


def combine(left, right):
    return dict(kind="bitwise_or", left=left, right=right)


def shift_left(operand, count):
    return dict(kind="word_shift", left_shift=True, operand=operand, count=count)


def little_u32(first):
    word = cast("u8", "u64", index(binding(0), integer(first)))
    for byte in range(1, 4):
        component = cast("u8", "u64", index(binding(0), integer(first + byte)))
        word = combine(word, shift_left(component, 8 * byte))
    return word


def header_hash():
    compressed, raw = binding(1), binding(2)
    zero = integer(0, "u64")
    invalid = compare("equal", compressed, zero)
    for condition in (
        compare("greater", compressed, integer(1052704, "u64")),
        compare("equal", raw, zero),
        compare("greater", raw, integer(1048576, "u64")),
    ):
        invalid = logical("logical_or", invalid, condition)
    return fingerprint(
        [SLICE], "u64",
        guard(compare("not_equal", dict(kind="slice_len", operand=binding(0)), integer(40)), return_value(zero)),
        local(1, "u64", little_u32(0)),
        local(2, "u64", little_u32(4)),
        guard(invalid, return_value(zero)),
        return_value(combine(shift_left(raw, 32), compressed)),
    )


def field_call_hash():
    reference = dict(impl_hash=FIELD, required_contract_hash=CONTRACT)
    signature = dict(parameters=[SLICE, "usize"], argument_roles=["shared", "value"], result="usize")
    call = dict(kind="direct_call", reference=reference, signature=signature, arguments=[binding(0), binding(1)])
    return fingerprint([SLICE, "usize"], "usize", return_value(call))


def span_hash():
    def widen(source, target, operand):
        return dict(kind="integer_conversion", source=source, target=target, mode="proof", operand=operand)

    def decode(first):
        lanes = []
        for lane in range(4):
            offset = first + lane
            position = arithmetic("add", binding(2), integer(offset)) if offset else binding(2)
            byte = widen("u8", "usize", index(binding(0), position))
            lanes.append(shift_left(byte, lane * 8) if lane else byte)
        return arithmetic("add", arithmetic("add", arithmetic("add", lanes[0], lanes[1]), lanes[2]), lanes[3])

    return fingerprint(
        [SLICE, "u8"], "u64",
        local(2, "usize", arithmetic("multiply", widen("u8", "usize", binding(1)), integer(8))),
        local(3, "usize", decode(0)),
        local(4, "usize", decode(4)),
        return_value(combine(shift_left(widen("usize", "u64", binding(3)), 32), widen("usize", "u64", binding(4)))),
    )


def varint_hash():
    """Encode the ordered decoder loop from its byte and index operands."""
    byte = index(binding(0), binding(2))
    payload = dict(kind="bitwise_and", left=byte, right=integer(127, "u8"))
    multiplied = arithmetic("multiply", integer(7), binding(2))
    count = dict(kind="integer_conversion", source="usize", target="u64",
                 mode="proof", operand=multiplied)
    shifted = dict(kind="dynamic_word_shift", left_shift=True,
                   operand=cast("u8", "u64", payload), count=count)
    length = dict(kind="slice_len", operand=binding(0))
    update = dict(kind="assign", place=dict(kind="local", id=1),
                  value=combine(binding(1), shifted))
    increment = dict(kind="assign", place=dict(kind="local", id=2),
                     value=arithmetic("add", binding(2), integer(1)))
    loop = dict(kind="while", condition=compare("less", binding(2), length),
                measure=dict(counter=2, bound=length, direction="increment_to_bound"),
                body=[update, increment])
    return fingerprint([SLICE], "u64", local(1, "u64", integer(0, "u64")),
                       local(2, "usize", integer(0)), loop, return_value(binding(1)))


def wire_field_hash():
    """Encode the wire field guards, decoder loop and packed exits."""
    def byte(value):
        return integer(value, "u8")

    def widen(operand):
        return dict(kind="integer_conversion", source="usize", target="u64", mode="proof", operand=operand)

    def reject(condition):
        return guard(condition, return_value(integer(0, "u64")))

    def branch(condition, *statements):
        return dict(kind="if", condition=condition, then_branch=list(statements), else_branch=[])

    def masked(operand, bits):
        return logical("bitwise_and", operand, byte(bits))

    def update(slot, value):
        return dict(kind="assign", place=dict(kind="local", id=slot), value=value)

    source, cursor, length, tag, at, value, shift, payload = map(binding, range(8))
    at_end = compare("equal", at, length)
    piece = dict(kind="dynamic_word_shift", left_shift=True,
                 operand=cast("u8", "u64", masked(payload, 127)), count=widen(shift))
    next_byte = update(4, arithmetic("add", at, integer(1)))
    loop = dict(kind="loop", body=[
        reject(logical("logical_or", at_end, compare("greater_or_equal", shift, integer(70)))),
        local(7, "u8", index(source, at)),
        next_byte,
        reject(logical("logical_and", compare("equal", shift, integer(63)), compare("greater", payload, byte(1)))),
        update(5, combine(value, piece)),
        branch(compare("less", payload, byte(128)),
               reject(logical("logical_and", compare("not_equal", shift, integer(0)),
                              compare("equal", payload, byte(0)))),
               dict(kind="break")),
        update(6, arithmetic("add", shift, integer(7))),
    ])
    offset = shift_left(widen(at), 8)
    field = cast("u8", "u64", tag)
    wire = masked(tag, 7)
    return fingerprint(
        [SLICE, "usize"], "u64",
        local(2, "usize", dict(kind="slice_len", operand=source)),
        reject(logical("logical_or", compare("greater_or_equal", cursor, length),
                       compare("equal", index(source, cursor), byte(0)))),
        local(3, "u8", index(source, cursor)),
        local(4, "usize", arithmetic("add", cursor, integer(1))),
        branch(compare("greater_or_equal", tag, byte(128)),
               reject(logical("logical_or", at_end, compare("not_equal", index(source, at), byte(1)))),
               next_byte),
        local(5, "u64", integer(0, "u64")),
        local(6, "usize", integer(0)),
        loop,
        branch(compare("equal", wire, byte(2)),
               reject(compare("greater", value, widen(arithmetic("subtract", length, at)))),
               return_value(combine(combine(shift_left(value, 24), offset), field))),
        reject(compare("not_equal", wire, byte(0))),
        return_value(combine(offset, field)),
    )


def wire_span_hash():
    """Encode the bounded span with distinct Usize and U64 operands."""
    source, cursor, tag, length, start, size, shift, payload = map(binding, range(8))

    def convert(source_type, target_type, operand):
        return dict(kind="integer_conversion", source=source_type, target=target_type,
                    mode="proof", operand=operand)

    def reject(condition):
        return guard(condition, return_value(integer(0, "u64")))

    def update(slot, value):
        return dict(kind="assign", place=dict(kind="local", id=slot), value=value)

    masked = logical("bitwise_and", payload, integer(127, "u8"))
    lane = dict(kind="dynamic_word_shift", left_shift=True, operand=cast("u8", "u64", masked),
                count=convert("usize", "u64", shift))
    merged = combine(convert("usize", "u64", size), lane)
    loop = dict(kind="loop", body=[
        reject(logical("logical_or", compare("equal", start, length), compare("greater", shift, integer(14)))),
        local(7, "u8", index(source, start)),
        update(4, arithmetic("add", start, integer(1))),
        update(5, convert("u64", "usize", merged)),
        dict(kind="if", condition=compare("less", payload, integer(128, "u8")), then_branch=[
            reject(logical("logical_and", compare("not_equal", shift, integer(0)),
                           compare("equal", payload, integer(0, "u8")))),
            dict(kind="break"),
        ], else_branch=[]),
        update(6, arithmetic("add", shift, integer(7))),
    ])
    return fingerprint(
        [SLICE, "usize", "u8"], "u64", local(3, "usize", dict(kind="slice_len", operand=source)),
        reject(logical("logical_or", compare("greater_or_equal", cursor, length),
                       compare("not_equal", index(source, cursor), tag))),
        local(4, "usize", arithmetic("add", cursor, integer(1))),
        local(5, "usize", integer(0)),
        local(6, "usize", integer(0)),
        loop,
        reject(compare("greater", size, arithmetic("subtract", length, start))),
        return_value(combine(shift_left(convert("usize", "u64", start), 32), convert("usize", "u64", size))),
    )


def quoted_length_hash():
    """Encode the bounded quoted-name scanner with an early loop exit."""
    def negated(operand):
        return dict(kind="logical_not", operand=operand)

    def dot(literal):
        window = dict(kind="range_slice", base=binding(0), start=integer(0), end=binding(1))
        expected = dict(kind="byte_string", length=len(literal), bytes=list(literal))
        return compare("equal", window, expected)

    def byte(operator, value):
        return compare(operator, binding(2), integer(value, "u8"))

    def outside(first, last):
        return negated(logical("logical_and", byte("greater_or_equal", first), byte("less_or_equal", last)))

    def branch(condition, *statements):
        return dict(kind="if", condition=condition, then_branch=list(statements), else_branch=[])

    zero = return_value(integer(0))
    length = binding(1)
    bound = dict(kind="slice_len", operand=binding(0))
    reserved = logical("logical_or",
                       logical("logical_or", compare("equal", length, integer(0)), dot(b".")), dot(b".."))
    invalid = outside(ord("a"), ord("z"))
    for test in (outside(ord("A"), ord("Z")), outside(ord("0"), ord("9")),
                 *(byte("not_equal", value) for value in b"._-")):
        invalid = logical("logical_and", invalid, test)
    increment = dict(kind="assign", place=dict(kind="local", id=1),
                     value=arithmetic("add", length, integer(1)))
    loop = dict(kind="while", condition=compare("less", length, bound),
                measure=dict(counter=1, bound=bound, direction="increment_to_bound"), body=[
                    guard(negated(compare("less_or_equal", length, integer(128))), dict(kind="break")),
                    local(2, "u8", index(binding(0), length)),
                    branch(byte("equal", ord('"')), guard(reserved, zero), return_value(length)),
                    guard(invalid, zero),
                    increment,
                ])
    return fingerprint([SLICE], "usize", local(1, "usize", integer(0)), loop, zero)


if __name__ == "__main__":
    print("29f94a3a", header_hash())
    print("01cca030", span_hash())
    print("55e78dd9", varint_hash())
    print("49990f8e", wire_field_hash())
    print("eb670e00", wire_span_hash())
    print("51a0864a", quoted_length_hash())
    print("d74cc35d call site", field_call_hash())
