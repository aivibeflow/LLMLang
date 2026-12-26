"""Independently encode the shipped framing JSON emitter's canonical AST."""

from bootstrap_decimal_reference import binding, guard, index, integer, local, logical, return_value
from bootstrap_length_reference import fingerprint
from bootstrap_prefix_reference import SLICE, VECTOR, literal, package_call
from bootstrap_projector_reference import byte_array, counted, direct, negate

SCANNER = "a80b34f9f6c5025beaeda5747b1e8a1006c609118f090df8f1067a322a09b10b"


def emitter_body_hash():
    source, prefix, output, hex_digits, cursor, current, escape, view = map(binding, range(8))

    def byte(value):
        return integer(value, "u8")

    def append(operand):
        return dict(kind="discard", value=package_call("stdlib.extend_from_slice", output, operand))

    def push(operand):
        return dict(kind="discard", value=package_call("stdlib.push_value", output, operand))

    def byte_range(start, end):
        return dict(kind="byte_ranges", ranges=[dict(start=start, end=end)])

    def nibble(operand):
        return index(hex_digits, dict(kind="integer_conversion", source="u8", target="usize",
                                      mode="proof", operand=operand))

    escapes = [(8, b"\\b"), (9, b"\\t"), (10, b"\\n"), (12, b"\\f"), (13, b"\\r"),
               (34, b'\\"'), (92, b"\\\\")]
    arms = [dict(pattern=byte_range(code, code), statements=[append(literal(data))])
            for code, data in escapes]
    high = nibble(dict(kind="word_shift", left_shift=False, operand=current, count=4))
    low = nibble(logical("bitwise_and", current, byte(15)))
    arms += [
        dict(pattern=byte_range(0, 31), statements=[
            local(6, "[U8; 6]", byte_array(byte(92), byte(117), byte(48), byte(48), high, low)),
            local(7, SLICE, dict(kind="range_slice", base=escape, start=integer(0))),
            append(view),
        ]),
        dict(pattern=dict(kind="wildcard"), statements=[push(current)]),
    ]
    return fingerprint(
        [SLICE, SLICE], VECTOR,
        local(2, VECTOR, package_call("stdlib.to_vec", prefix)),
        guard(negate(direct(SCANNER, "bool", [SLICE], ["shared"], source)),
              return_value(package_call("stdlib.to_vec", literal(b"")))),
        push(byte(34)),
        local(3, "[U8; 16]", byte_array(*(byte(code) for code in b"0123456789abcdef"))),
        local(4, "usize", integer(0)),
        counted(4, dict(kind="slice_len", operand=source),
                local(5, "u8", index(source, cursor)),
                dict(kind="match", scrutinee=current, arms=arms)),
        push(byte(34)),
        return_value(output),
    )


if __name__ == "__main__":
    print("8506c451", emitter_body_hash())
