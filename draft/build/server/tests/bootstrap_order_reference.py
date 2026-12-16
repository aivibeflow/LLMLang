"""Independently encode the U018 framing byte comparator."""

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, index, integer, local, return_value
from bootstrap_length_reference import fingerprint


def comparator_hash():
    left, right, a_length, b_length, length, at = map(binding, range(6))
    temporary = 1 << 31
    shorter = compare("less", a_length, b_length)
    longer = compare("greater", a_length, b_length)
    word = lambda value: return_value(integer(value, "i32"))
    join = lambda value: dict(kind="temp_let", id=temporary, ty="usize", initializer=value)
    load_a, load_b = index(left, at), index(right, at)
    return fingerprint(
        ["Sequence<U8>", "Sequence<U8>"], "i32",
        local(2, "usize", dict(kind="slice_len", operand=left)),
        local(3, "usize", dict(kind="slice_len", operand=right)),
        dict(kind="if", condition=shorter, then_branch=[join(a_length)], else_branch=[join(b_length)]),
        local(4, "usize", binding(temporary)),
        local(5, "usize", integer(0)),
        dict(kind="while", condition=compare("less", at, length),
             measure=dict(counter=5, bound=length, direction="increment_to_bound"),
             body=[guard(compare("less", load_a, load_b), word(-1)),
                   guard(compare("greater", load_a, load_b), word(1)),
                   dict(kind="assign", place=dict(kind="local", id=5),
                        value=arithmetic("add", at, integer(1)))]),
        dict(kind="if", condition=shorter, then_branch=[word(-1)],
             else_branch=[dict(kind="if", condition=longer, then_branch=[word(1)], else_branch=[word(0)])]),
    )


def source_signature_hash():
    signature = b"() -> U8"
    literal = dict(kind="byte_string", length=len(signature), bytes=list(signature))
    return fingerprint(["Sequence<U8>"], "bool",
                       return_value(compare("not_equal", binding(0), literal)))


def projector_leaf_call_hash():
    reference = dict(
        impl_hash="d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26",
        required_contract_hash="64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
    )
    signature = dict(parameters=["Sequence<U8>"], argument_roles=["shared"], result="Vector<U8>")
    call = dict(kind="direct_call", reference=reference, signature=signature, arguments=[binding(0)])
    return fingerprint(["Sequence<U8>"], "Vector<U8>", return_value(call))


def projector_link_window_hash(swapped=False):
    window = dict(kind="range_slice", base=binding(1), start=integer(0), end=integer(64))
    operands = (window, binding(0)) if swapped else (binding(0), window)
    return fingerprint(["Sequence<U8>", "Sequence<U8>"], "bool",
                       return_value(compare("equal", *operands)))


def projector_exclusive_guard_hash():
    reference = dict(
        impl_hash="dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9",
        required_contract_hash="64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
    )
    signature = dict(parameters=["Sequence<U8>", "MutSequence<U8>"],
                     argument_roles=["shared", "exclusive"], result="bool")
    initial = dict(kind="array_literal", length=4, elements=[integer(0, "u8")] * 4)
    call = dict(kind="direct_call", reference=reference, signature=signature, arguments=[binding(0), binding(1)])
    return fingerprint(["Sequence<U8>"], "bool", local(1, "[U8; 4]", initial), return_value(call))



if __name__ == "__main__":
    print("9923e5d4", comparator_hash())
    print("3f6971a5 source signature check", source_signature_hash())
    print("3f6971a5 exact borrowed leaf call", projector_leaf_call_hash())
    print("3f6971a5 ordered link window", projector_link_window_hash(), projector_link_window_hash(swapped=True))
    print("3f6971a5 exclusive guard call", projector_exclusive_guard_hash())
