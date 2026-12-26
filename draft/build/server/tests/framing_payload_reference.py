"""Encode the archived opaque payload renderer from its spans and Base64 lanes."""

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, index, integer, local, logical, return_value
from bootstrap_length_reference import fingerprint
from bootstrap_prefix_reference import SLICE, VECTOR, literal, package_call
from bootstrap_projector_reference import counted, store
from framing_type_reference import direct

SPAN = "eb670e00848743aa4ecd7b6b6e7fa7f31833160097b7edbd0c6be3a8d5b88384"
JSON = "8506c4516fc1cd90a0cf6ff3eb0f69052d85a9aa742e18665dff440d52b5cbc4"
ALPHABET = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"


def body_hash():
    """Preserve guarded reads, replacement of the prefix and lexical Base64 order."""
    (source, prefix, fmt_field, fmt_start, fmt_end, fmt, fmt_index, data_field, data_start,
     data_end, data, output, alphabet, cursor, length, first, second, third) = map(binding, range(18))

    def shift(value, count, left=False):
        return dict(kind="word_shift", left_shift=left, operand=value, count=count)

    def to_index(value, source_type):
        return dict(kind="integer_conversion", source=source_type, target="usize", mode="proof", operand=value)

    def add(left, right):
        return arithmetic("add", left, integer(right))

    def size(value):
        return dict(kind="slice_len", operand=value)

    def span(cursor, tag):
        return direct(SPAN, "u64", [SLICE, "usize", "u8"], ["shared", "value", "value"],
                      source, cursor, integer(tag, "u8"))

    def low(field):
        return dict(kind="word_cast", source="u64", target="u32", operand=field)

    def view(first, last):
        return dict(kind="range_slice", base=source, start=first, end=last)

    def masked(value, bits):
        return logical("bitwise_and", value, integer(bits, "u64"))

    def append(data):
        return dict(kind="discard", value=package_call("stdlib.extend_from_slice", output, literal(data)))

    def push(identifier):
        return dict(kind="discard", value=package_call("stdlib.push_value", output, binding(identifier)))

    def exists(delta):
        return compare("less", add(cursor, delta), length)

    def octet(delta):
        return dict(kind="word_cast", source="u8", target="u64",
                    operand=index(data, add(cursor, delta) if delta else cursor))

    empty = return_value(package_call("stdlib.to_vec", literal(b"")))
    bad_format = logical("logical_or", compare("less", index(fmt, fmt_index), integer(33, "u8")),
                         compare("greater", index(fmt, fmt_index), integer(126, "u8")))
    zero_field = lambda field: compare("equal", field, integer(0, "u64"))
    third_lane = logical("bitwise_or", shift(masked(second, 15), 2, left=True), shift(third, 6))
    return fingerprint(
        [SLICE, SLICE], VECTOR,
        local(2, "u64", span(integer(0), 10)), guard(zero_field(fmt_field), empty),
        local(3, "usize", to_index(shift(fmt_field, 32), "u64")),
        local(4, "usize", arithmetic("add", fmt_start, to_index(low(fmt_field), "u32"))),
        local(5, SLICE, view(fmt_start, fmt_end)), guard(compare("equal", size(fmt), integer(0)), empty),
        local(6, "usize", integer(0)), counted(6, size(fmt), guard(bad_format, empty)),
        local(7, "u64", span(fmt_end, 18)),
        local(8, "usize", to_index(shift(data_field, 32), "u64")),
        local(9, "usize", arithmetic("add", data_start, to_index(low(data_field), "u32"))),
        guard(logical("logical_or", zero_field(data_field), compare("not_equal", data_end, size(source))), empty),
        local(10, SLICE, view(data_start, data_end)),
        local(11, VECTOR, package_call("stdlib.to_vec", prefix)), append(b'{"format":'),
        store(11, direct(JSON, VECTOR, [SLICE, SLICE], ["shared", "shared"], fmt, output)),
        guard(compare("equal", size(output), integer(0)), return_value(output)),
        append(b',"payload":"'), local(12, SLICE, literal(ALPHABET)),
        local(13, "usize", integer(0)), local(14, "usize", size(data)),
        dict(kind="loop", body=[
            guard(dict(kind="logical_not", operand=compare("less", cursor, length)), dict(kind="break")),
            local(15, "u64", octet(0)),
            local(16, "u64", integer(0, "u64")), guard(exists(1), store(16, octet(1))),
            local(17, "u64", integer(0, "u64")), guard(exists(2), store(17, octet(2))),
            local(18, "u8", index(alphabet, to_index(shift(first, 2), "u64"))), push(18),
            local(19, "u8", index(alphabet, to_index(logical("bitwise_or", shift(masked(first, 3), 4, left=True),
                                                           shift(second, 4)), "u64"))), push(19),
            local(20, "u8", integer(61, "u8")),
            guard(exists(1), store(20, index(alphabet, to_index(third_lane, "u64")))), push(20),
            local(21, "u8", integer(61, "u8")),
            guard(exists(2), store(21, index(alphabet, to_index(masked(third, 63), "u64")))), push(21),
            store(13, add(cursor, 3)),
        ]),
        append(b'"}'), return_value(output),
    )


if __name__ == "__main__":
    print(body_hash())
