"""Encode the archived enum declaration renderer from its wire and JSON structure."""

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, index, integer, local, logical, return_value
from bootstrap_length_reference import fingerprint
from bootstrap_prefix_reference import SLICE, VECTOR, literal, package_call
from bootstrap_projector_reference import store
from framing_type_reference import FIELD, direct

IDENTIFIER = "d16444f4ae7ba772dd8ad237363cf1e5efdeda15c902ee6164f9dbe9c275a852"


def body_hash():
    """Preserve variant order, exact frame bounds and all three payload shapes."""
    (payload, declaration, outer_start, enumeration, output, cursor, count, variant_field,
     variant_start, variant, name_field, name_start, name_end, identifier, payload_field,
     payload_start, payload_kind) = map(binding, range(17))

    def field(source, offset):
        return direct(FIELD, "u64", [SLICE, "usize"], ["shared", "value"], source, offset)

    def shift(operand, count):
        return dict(kind="word_shift", left_shift=False, operand=operand, count=count)

    def mask(operand, width):
        return logical("bitwise_and", operand, integer(width, "u64"))

    def to_index(operand):
        return dict(kind="integer_conversion", source="u64", target="usize", mode="proof", operand=operand)

    def start(operand):
        return to_index(mask(shift(operand, 8), 65535))

    def end(operand, first):
        return arithmetic("add", first, to_index(shift(operand, 24)))

    def size(operand):
        return dict(kind="slice_len", operand=operand)

    def view(base, start, **bound):
        return dict(kind="range_slice", base=base, start=start, **bound)

    def bad_tag(operand, tag):
        return compare("not_equal", mask(operand, 255), integer(tag, "u64"))

    def append(operand):
        return dict(kind="discard", value=package_call("stdlib.extend_from_slice", output, operand))

    def invert(operand):
        return dict(kind="logical_not", operand=operand)

    def either(left, right):
        return logical("logical_or", left, right)

    empty = return_value(package_call("stdlib.to_vec", literal(b"")))
    valid_name = direct(IDENTIFIER, "bool", [SLICE, "bool"], ["shared", "value"],
                        identifier, dict(kind="bool", value=True))
    comma = dict(kind="discard", value=package_call("stdlib.push_value", output, integer(44, "u8")))
    choice = dict(kind="if", condition=compare("equal", payload_kind, integer(5, "u8")),
                  then_branch=[append(literal(b'"I64"'))], else_branch=[
                      dict(kind="if", condition=compare("equal", payload_kind, integer(9, "u8")),
                           then_branch=[append(literal(b'"U64"'))], else_branch=[empty]),
                  ])
    optional_payload = dict(kind="if", condition=compare("not_equal", name_end, size(variant)),
                            then_branch=[
                                local(14, "u64", field(variant, name_end)),
                                local(15, "usize", start(payload_field)),
                                guard(either(either(bad_tag(payload_field, 18),
                                                    compare("not_equal", shift(payload_field, 24), integer(1, "u64"))),
                                             compare("not_equal", arithmetic("add", payload_start, integer(1)),
                                                     size(variant))), empty),
                                local(16, "u8", index(variant, payload_start)),
                                choice,
                            ], else_branch=[])
    return fingerprint(
        [SLICE], VECTOR,
        guard(compare("greater", size(payload), integer(2048)), empty),
        local(1, "u64", field(payload, integer(0))),
        local(2, "usize", start(declaration)),
        guard(either(bad_tag(declaration, 18), compare("not_equal", end(declaration, outer_start), size(payload))), empty),
        local(3, SLICE, view(payload, outer_start)),
        local(4, VECTOR, package_call("stdlib.to_vec", literal(b'{"copy_policy":"copyable","kind":"enum","variants":['))),
        local(5, "usize", integer(0)), local(6, "usize", integer(0)),
        dict(kind="loop", body=[
            guard(invert(compare("less", cursor, size(enumeration))), dict(kind="break")),
            guard(compare("equal", count, integer(16)), empty),
            local(7, "u64", field(enumeration, cursor)), guard(bad_tag(variant_field, 18), empty),
            local(8, "usize", start(variant_field)), store(5, end(variant_field, variant_start)),
            local(9, SLICE, view(enumeration, variant_start, end=cursor)),
            local(10, "u64", field(variant, integer(0))), guard(bad_tag(name_field, 10), empty),
            local(11, "usize", start(name_field)), local(12, "usize", end(name_field, name_start)),
            local(13, SLICE, view(variant, name_start, end=name_end)),
            guard(invert(valid_name), empty), guard(compare("not_equal", count, integer(0)), comma),
            append(literal(b'{"name":"')), append(identifier), append(literal(b'","payload":[')),
            optional_payload, append(literal(b']}')), store(6, arithmetic("add", count, integer(1))),
        ]),
        guard(compare("equal", count, integer(0)), empty),
        append(literal(b']}')), return_value(output),
    )


if __name__ == "__main__":
    print(body_hash())
