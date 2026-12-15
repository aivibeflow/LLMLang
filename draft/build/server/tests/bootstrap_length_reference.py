"""Independently encode the U018 header reader and the pinned field-call probe."""

from hashlib import sha256
import json

from bootstrap_decimal_reference import binding, cast, compare, guard, index, integer, local, logical, return_value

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


if __name__ == "__main__":
    print("29f94a3a", header_hash())
    print("d74cc35d call site", field_call_hash())
