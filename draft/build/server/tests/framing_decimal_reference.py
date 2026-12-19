"""Independently encode the shipped framing decimal emitter for U018."""

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, index, integer, local, logical, return_value
from bootstrap_length_reference import fingerprint
from bootstrap_prefix_reference import SLICE, VECTOR, package_call
from bootstrap_projector_reference import byte_array, plus_one, store, store_at


def emitter_body_hash():
    value, signed, prefix, output, magnitude, digits, used = map(binding, range(7))
    temporary = 1 << 31

    def word(value):
        return integer(value, "u64")

    def byte(value):
        return integer(value, "u8")

    def select(initializer):
        return dict(kind="temp_let", id=temporary, ty="u64", initializer=initializer)

    def push(operand):
        return dict(kind="discard", value=package_call("stdlib.push_value", output, operand))

    parity = logical("bitwise_and", value, word(1))
    digit = dict(kind="integer_conversion", source="u64", target="u8", mode="proof",
                 operand=arithmetic("remainder", magnitude, word(10)))
    return fingerprint(
        ["u64", "bool", SLICE], VECTOR,
        local(3, VECTOR, package_call("stdlib.to_vec", prefix)),
        dict(kind="if", condition=signed,
             then_branch=[select(dict(kind="word_shift", left_shift=False, operand=value, count=1))],
             else_branch=[select(value)]),
        local(4, "u64", binding(temporary)),
        dict(kind="if", condition=logical("logical_and", signed, compare("not_equal", parity, word(0))),
             then_branch=[push(byte(45)), store(4, arithmetic("add", magnitude, word(1)))], else_branch=[]),
        local(5, "[U8; 20]", byte_array(*[byte(0)] * 20)),
        local(6, "usize", integer(0)),
        dict(kind="loop", body=[
            store_at(5, used, arithmetic("add", byte(48), digit)), plus_one(6),
            store(4, arithmetic("divide", magnitude, word(10))),
            guard(compare("equal", magnitude, word(0)), dict(kind="break")),
        ]),
        dict(kind="loop", body=[
            guard(compare("equal", used, integer(0)), dict(kind="break")),
            store(6, arithmetic("subtract", used, integer(1))),
            push(index(digits, used)),
        ]),
        return_value(output),
    )


if __name__ == "__main__":
    print("4c2f64de", emitter_body_hash())
