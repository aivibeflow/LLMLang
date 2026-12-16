"""Encode independent BodyHash inputs for U018's decimal parser and zero arrays."""

from hashlib import sha256
import json

BYTE_SLICE = "Sequence<U8>"
PARAMETERS = [BYTE_SLICE, "usize", "MutSequence<U8>"]
TOKEN = "5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f"
REQUIREMENT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"


def body_hash(*statements):
    envelope = dict(encoding_version=1, body=dict(
        parameters=PARAMETERS, result="usize", statements=list(statements),
    ))
    encoded = json.dumps(envelope, sort_keys=True, separators=(",", ":")).encode()
    return sha256(b"llmlang-semantic-ast/v1\0" + encoded).hexdigest()


def binding(number):
    return dict(kind="binding", id=number)


def local(number, ty, initializer):
    return dict(kind="let", id=number, ty=ty, initializer=initializer)


def integer(value, ty="usize"):
    return dict(kind="integer", ty=ty, value=str(value))


def return_value(value):
    return dict(kind="return", value=value)


def arithmetic(operator, left, right):
    return dict(kind="checked_arithmetic", operator=operator, left=left, right=right)


def compare(operator, left, right):
    return dict(kind="compare", operator=operator, left=left, right=right)


def logical(kind, left, right):
    return dict(kind=kind, left=left, right=right)


def guard(condition, statement):
    return dict(kind="if", condition=condition, then_branch=[statement], else_branch=[])


def cast(source, target, operand):
    return dict(kind="word_cast", source=source, target=target, operand=operand)


def index(base, at):
    return dict(kind="index", base=base, index=at)


def scan(input_bytes, start, token, implementation=TOKEN, requirement=REQUIREMENT):
    literal = dict(kind="byte_string", length=len(token), bytes=list(token))
    return dict(kind="direct_call", arguments=[input_bytes, start, literal],
                reference=dict(impl_hash=implementation, required_contract_hash=requirement),
                signature=dict(parameters=[BYTE_SLICE, "usize", BYTE_SLICE],
                               argument_roles=["shared", "value", "shared"], result="usize"))


def write_local(number, value):
    return dict(kind="assign", place=dict(kind="local", id=number), value=value)


def write_byte(output, offset, value, shift):
    if shift:
        value = dict(kind="word_shift", left_shift=False, operand=value, count=shift)
    place = dict(kind="element", base=output, index=integer(offset))
    return dict(kind="assign", place=place, value=cast("u64", "u8", value))


def decimal_hash(implementation=TOKEN, requirement=REQUIREMENT):
    source, start, output, length, first, cursor, value, digit, end = map(binding, range(9))
    zero, nine = integer(ord("0"), "u8"), integer(ord("9"), "u8")
    reject = return_value(arithmetic("add", length, integer(1)))
    digit_outside_range = logical("logical_or", compare("less", digit, zero),
                                  compare("greater", digit, nine))
    accumulate = arithmetic("add", arithmetic("multiply", value, integer(10, "u64")),
                            cast("u8", "u64", arithmetic("subtract", digit, zero)))
    too_many_digits = compare("greater", value, integer((1 << 31) - 1, "u64"))
    advance = write_local(5, arithmetic("add", cursor, integer(1)))
    leading_zero = logical("logical_and",
                           compare("greater", arithmetic("subtract", cursor, first), integer(1)),
                           compare("equal", index(source, first), zero))
    wrong_suffix = logical("logical_or", compare("greater", end, length),
                           compare("not_equal", end, arithmetic("add", cursor, integer(4))))
    return body_hash(
        local(3, "usize", dict(kind="slice_len", operand=source)),
        guard(compare("not_equal", dict(kind="slice_len", operand=output), integer(4)), reject),
        local(4, "usize", scan(source, start, b"", implementation, requirement)),
        local(5, "usize", first),
        local(6, "u64", integer(0, "u64")),
        dict(kind="while", condition=compare("less", cursor, length),
             measure=dict(counter=5, bound=length, direction="increment_to_bound"),
             body=[local(7, "u8", index(source, cursor)), guard(digit_outside_range, dict(kind="break")),
                   write_local(6, accumulate), guard(too_many_digits, reject), advance]),
        guard(logical("logical_or", compare("equal", cursor, first), leading_zero), reject),
        local(8, "usize", scan(source, cursor, b"_i32", implementation, requirement)),
        guard(wrong_suffix, reject),
        *(write_byte(output, offset, value, shift) for offset, shift in enumerate((24, 16, 8, 0))),
        return_value(end),
    )


def zero_array_hash(length):
    """Encode a probe with a single initialized array and a read at start."""
    array = dict(kind="array_literal", length=length, elements=[integer(0)] * length)
    return body_hash(local(3, f"[Usize; {length}]", array),
                     return_value(index(binding(3), binding(1))))


if __name__ == "__main__":
    print("cf609c00", decimal_hash())
    for count in (8, 14):
        print(count, zero_array_hash(count))
