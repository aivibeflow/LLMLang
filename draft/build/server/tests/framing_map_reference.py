"""Encode the archived framing map conversion independently of source lowering."""

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, integer, local, logical, return_value
from bootstrap_length_reference import fingerprint
from bootstrap_prefix_reference import SLICE, VECTOR, literal, package_call
from bootstrap_projector_reference import store
from framing_type_reference import FIELD, direct

JSON = "8506c4516fc1cd90a0cf6ff3eb0f69052d85a9aa742e18665dff440d52b5cbc4"
VARINT = "55e78dd951522e79c08aa5f8cffb519b20e67079b7346fd5585002f7c5ac5086"
DECIMAL = "4c2f64de640216bbd3c57a0ecac833be1c9a451b5f44e930c5d116e0b6d36e5c"


def body_hash():
    """Retain the prefix replacement, exact wire framing and ordered exits."""
    source, strings, prefix, output, key, start, end, value, text_start, text_end, number = map(binding, range(11))

    def extract(field, shift, mask=None):
        word = dict(kind="word_shift", left_shift=False, operand=field, count=shift)
        if mask is not None:
            word = logical("bitwise_and", word, integer(mask, "u64"))
        return dict(kind="integer_conversion", source="u64", target="usize", mode="proof", operand=word)

    def wrong_tag(field, tag):
        return compare("not_equal", logical("bitwise_and", field, integer(255, "u64")), integer(tag, "u64"))

    def field_at(cursor):
        return direct(FIELD, "u64", [SLICE, "usize"], ["shared", "value"], source, cursor)

    def quote_value(first, last):
        window = dict(kind="range_slice", base=source, start=first, end=last)
        return direct(JSON, VECTOR, [SLICE, SLICE], ["shared", "shared"], window, output)

    def push(octet):
        return dict(kind="discard", value=package_call("stdlib.push_value", output, integer(octet, "u8")))

    length = dict(kind="slice_len", operand=source)
    success = return_value(output)
    empty = return_value(package_call("stdlib.to_vec", literal(b"")))
    suffix = dict(kind="range_slice", base=source, start=arithmetic("add", end, integer(1)))
    return fingerprint(
        [SLICE, "bool", SLICE], VECTOR,
        local(3, VECTOR, package_call("stdlib.to_vec", prefix)),
        local(4, "u64", field_at(integer(0))),
        guard(wrong_tag(key, 10), empty),
        local(5, "usize", extract(key, 8, 65535)),
        local(6, "usize", arithmetic("add", start, extract(key, 24))),
        guard(compare("equal", start, end), empty),
        store(3, quote_value(start, end)),
        guard(compare("equal", dict(kind="slice_len", operand=output), integer(0)), success),
        push(58),
        local(7, "u64", field_at(end)),
        dict(kind="if", condition=strings, then_branch=[
            guard(wrong_tag(value, 18), empty),
            local(8, "usize", extract(value, 8, 65535)),
            local(9, "usize", arithmetic("add", text_start, extract(value, 24))),
            guard(compare("not_equal", text_end, length), empty),
            return_value(quote_value(text_start, text_end)),
        ], else_branch=[]),
        dict(kind="if", condition=compare("equal", value, integer(0, "u64")), then_branch=[
            guard(compare("not_equal", end, length), empty), push(48), success,
        ], else_branch=[]),
        guard(logical("logical_or", wrong_tag(value, 16),
                      compare("not_equal", extract(value, 8, 65535), length)), empty),
        local(10, "u64", direct(VARINT, "u64", [SLICE], ["shared"], suffix)),
        guard(compare("greater", number, integer(4294967295, "u64")), empty),
        return_value(direct(DECIMAL, VECTOR, ["u64", "bool", SLICE], ["value", "value", "shared"],
                            number, dict(kind="bool", value=False), output)),
    )


if __name__ == "__main__":
    print(body_hash())
