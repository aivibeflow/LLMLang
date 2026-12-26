"""Independently encode the complete historical row projector 3f6971a5."""

from functools import reduce

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, index, integer, local, logical, return_value
from bootstrap_decimal_reference import cast
from bootstrap_length_reference import fingerprint, FIELD, CONTRACT
from bootstrap_prefix_reference import SLICE, VECTOR, literal, package_call

WORD = "usize"


def branch(condition, *statements):
    return dict(kind="if", condition=condition, then_branch=list(statements), else_branch=[])


def either(*conditions):
    return reduce(lambda left, right: logical("logical_or", left, right), conditions)


def both(left, right):
    return logical("logical_and", left, right)


def negate(operand):
    return dict(kind="logical_not", operand=operand)


def add(operand, constant):
    return arithmetic("add", operand, integer(constant))


def plus_one(identifier):
    return store(identifier, add(binding(identifier), 1))


def store(identifier, value):
    return dict(kind="assign", place=dict(kind="local", id=identifier), value=value)


def store_at(identifier, offset, value):
    return dict(kind="assign", place=dict(kind="element", base=binding(identifier), index=offset), value=value)


def counted(identifier, bound, *statements):
    return dict(kind="while", condition=compare("less", binding(identifier), bound),
                body=[*statements, plus_one(identifier)],
                measure=dict(counter=identifier, bound=bound, direction="increment_to_bound"))


def direct(impl, result, types, roles, *args):
    return dict(kind="direct_call",
                reference=dict(impl_hash=impl, required_contract_hash=CONTRACT),
                signature=dict(parameters=types, argument_roles=roles, result=result),
                arguments=list(args))


def byte_array(*elements):
    return dict(kind="array_literal", length=len(elements), elements=list(elements))


def projector_field_scan(mode):
    """Encode the shared eight-field scan with its exact length-field call."""
    inputs, implementation, contract, signature = map(binding, range(4))
    length, starts, ends, offset, field, end, cursor = map(binding, range(6, 13))
    platform_ok = binding(13)
    empty = return_value(package_call("stdlib.to_vec", literal(b"")))
    mode_is = lambda value: compare("equal", mode, integer(value, "u8"))
    length_of = lambda operand: dict(kind="slice_len", operand=operand)
    window = lambda source, start, end: dict(kind="range_slice", base=source, start=start, end=end)
    cell = lambda number: window(inputs, index(starts, integer(number)), index(ends, integer(number)))
    choice_slot = 1 << 31
    join = lambda choice: dict(kind="temp_let", id=choice_slot, ty="bool", initializer=choice)

    rows_loop = counted(
        10, integer(8),
        local(11, WORD, direct(FIELD, WORD, [SLICE, WORD], ["shared", "value"], inputs, offset)),
        guard(compare("greater", end, length), empty),
        store(9, add(offset, 4)),
        branch(
            either(*(compare("equal", field, integer(i)) for i in (0, 2, 3, 6))),
            guard(compare("not_equal", arithmetic("subtract", end, offset), integer(64)), empty),
            local(12, WORD, offset),
            counted(12, end, dict(kind="match", scrutinee=index(inputs, cursor), arms=[
                dict(pattern=dict(kind="byte_ranges", ranges=[dict(start=48, end=57), dict(start=97, end=102)]),
                     statements=[]),
                dict(pattern=dict(kind="wildcard"), statements=[empty]),
            ])),
        ),
        store_at(7, field, offset),
        store_at(8, field, end),
        store(9, end),
    )
    platform = dict(kind="if", condition=mode_is(4), then_branch=[join(both(
        compare("equal", cell(4), literal(b"x86_64")), compare("equal", cell(5), literal(b"linux")),
    ))], else_branch=[join(both(
        compare("equal", index(starts, integer(4)), index(ends, integer(4))),
        compare("equal", index(starts, integer(5)), index(ends, integer(5))),
    ))])
    return (
        local(6, WORD, length_of(inputs)),
        local(7, "[Usize; 8]", byte_array(*[integer(0)] * 8)),
        local(8, "[Usize; 8]", byte_array(*[integer(0)] * 8)),
        local(9, WORD, integer(0)), local(10, WORD, integer(0)),
        rows_loop, platform, local(13, "bool", binding(choice_slot)),
        guard(either(
            compare("not_equal", offset, length), negate(platform_ok),
            *(compare("not_equal", cell(i), required) for i, required in
              [(0, implementation), (2, contract), (3, signature), (6, signature)]),
        ), empty),
        local(14, SLICE, cell(7)), local(15, SLICE, cell(1)),
    )


def projector_body_hash():
    implementation, contract, signature, mode, links = map(binding, range(1, 6))
    source_signature, body, operands, frame = map(binding, range(14, 18))
    empty = return_value(package_call("stdlib.to_vec", literal(b"")))
    byte = lambda value: integer(value, "u8")
    mode_is = lambda value: compare("equal", mode, byte(value))
    length_of = lambda operand: dict(kind="slice_len", operand=operand)
    check_signature = lambda text: compare("not_equal", source_signature, literal(text))
    window = lambda source, start, end: dict(kind="range_slice", base=source, start=start, end=end)
    rows = [b"() -> U8", b"(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec",
            b"(input: ByteSlice, callee_arity: U8) -> Bool", b"(input: ByteSlice, count: I32) -> I32"]
    leaf = lambda impl, *args: return_value(direct(impl, VECTOR, [SLICE] * len(args), ["shared"] * len(args), *args))
    append = lambda value: dict(kind="discard", value=package_call("stdlib.extend_from_slice", frame, value))
    return fingerprint(
        [SLICE, SLICE, SLICE, SLICE, "u8", SLICE], VECTOR,
        *projector_field_scan(mode),
        branch(mode_is(4),
               guard(either(check_signature(rows[0]),
                            compare("not_equal", implementation, literal(b"55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45")),
                            compare("not_equal", contract, literal(CONTRACT.encode())),
                            compare("not_equal", links, literal(b"8467d0fcc441b3e7a60b61736a57c534afb80b3106d6abaeaa74947af2cd668f"))), empty),
               leaf("d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26", body)),
        branch(mode_is(3),
               guard(either(check_signature(rows[1]),
                            compare("not_equal", implementation, literal(b"bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3")),
                            compare("not_equal", contract, literal(CONTRACT.encode())),
                            compare("not_equal", signature, literal(b"92cc8408632a0ca1e8854bdc7a9a0fc230e49f614542ad8cd54c40e4dab9bef8")),
                            compare("not_equal", links, literal(
                                b"d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f"
                                b"8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c"))), empty),
               leaf("abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338", body)),
        branch(mode_is(2), guard(check_signature(rows[2]), empty),
               leaf("460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db", body, links)),
        branch(mode_is(1),
               guard(either(check_signature(rows[3]), compare("not_equal", length_of(links), integer(256)),
                            compare("equal", implementation, window(links, integer(0), integer(64))),
                            compare("equal", implementation, window(links, integer(128), integer(192)))), empty),
               leaf("b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06", body, links)),
        guard(compare("equal", source_signature, literal(b"(index: I32) -> I32")),
              leaf("e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de", body)),
        guard(compare("equal", source_signature, literal(b"(input: ByteSlice, offset: I32) -> I32")),
              leaf("085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6", body)),
        guard(check_signature(b"(length: I32, capacity: I32) -> I32"), empty),
        local(16, "[U8; 4]", byte_array(*[byte(0)] * 4)),
        guard(negate(direct("dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9",
                            "bool", [SLICE, "MutSequence<U8>"], ["shared", "exclusive"], body, operands)), empty),
        local(17, VECTOR, package_call("stdlib.to_vec", literal(b"LSX\x02p\x00\x00\x00\x00p\x01\x00\x00\x00"))),
        append(byte_array(byte(60), index(operands, integer(0)), index(operands, integer(1)), byte(0), byte(0))),
        append(literal(b"b\x02\x06\x00\x00")),
        append(byte_array(byte(99), byte(0), byte(0), byte(0), index(operands, integer(2)))),
        append(literal(b"r\x04\x00\x00\x00")),
        append(byte_array(byte(99), byte(0), byte(0), byte(0), index(operands, integer(3)))),
        return_value(frame),
    )


def guard_dispatch_body_hash():
    """Encode the mode-three scan and the call that only receives the selected fields."""
    rewrite = "b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af"
    return fingerprint(
        [SLICE] * 5, VECTOR,
        local(5, "u8", integer(3, "u8")), *projector_field_scan(binding(5)),
        return_value(direct(rewrite, VECTOR, [SLICE] * 5, ["shared"] * 5,
                            *(binding(i) for i in (15, 14, 1, 3, 4)))),
    )


def field_bytes_hash():
    """Encode the framing record emitter and its exact span call."""
    record, fields, count, output, field, packed, start, length, base = map(binding, range(9))

    def widen(source, operand):
        return dict(kind="integer_conversion", source=source, target=WORD, mode="proof", operand=operand)

    def append(source, first, last):
        view = dict(kind="range_slice", base=source, start=first, end=last)
        return dict(kind="discard", value=package_call("stdlib.extend_from_slice", output, view))

    span_id = "01cca030fe351f004c417ec74325ed53c2699ad6b96271bff00ef171e908f30e"
    span = direct(span_id, "u64", [SLICE, "u8"], ["shared", "value"], fields, field)
    high = dict(kind="word_shift", operand=packed, count=32, left_shift=False)
    loop = dict(kind="while", condition=compare("less", field, count),
                measure=dict(counter=4, bound=count, direction="increment_to_bound"), body=[
                    local(5, "u64", span),
                    local(6, WORD, widen("u64", high)),
                    local(7, WORD, widen("u32", cast("u64", "u32", packed))),
                    local(8, WORD, arithmetic("multiply", widen("u8", field), integer(8))),
                    append(fields, add(base, 4), add(base, 8)),
                    append(record, start, arithmetic("add", start, length)),
                    store(4, arithmetic("add", field, integer(1, "u8"))),
                ])
    return fingerprint([SLICE, SLICE, "u8"], VECTOR,
                       local(3, VECTOR, package_call("stdlib.to_vec", literal(b""))),
                       local(4, "u8", integer(0, "u8")), loop, return_value(output))


def verification_material_hash():
    """Encode the ordered verification record construction and final check."""
    record, fields, data, field, packed, start, length = map(binding, range(7))
    span_id = "01cca030fe351f004c417ec74325ed53c2699ad6b96271bff00ef171e908f30e"
    check_id = "6a0fa31ef87dc43af8c98282f5bf61cbc9839223319c4bca5f3251a914a989b7"
    byte = lambda value: integer(value, "u8")
    emit = lambda name, value: dict(kind="discard", value=package_call("stdlib." + name, data, value))
    window = lambda first, last: dict(kind="range_slice", base=record, start=first, end=last)
    widen = lambda source, value: dict(kind="integer_conversion", source=source, target=WORD, mode="proof", operand=value)
    bound = byte(5)
    loop = dict(kind="while", condition=compare("less", field, bound),
                measure=dict(counter=3, bound=bound, direction="increment_to_bound"), body=[
                    local(4, "u64", direct(span_id, "u64", [SLICE, "u8"], ["shared", "value"], fields, field)),
                    local(5, WORD, widen("u64", dict(kind="word_shift", operand=packed, count=32, left_shift=False))),
                    local(6, WORD, widen("u32", cast("u64", "u32", packed))),
                    emit("extend_from_slice", literal(b',"')),
                    emit("extend_from_slice", window(start, arithmetic("add", start, length))),
                    emit("push_value", byte(34)),
                    store(3, arithmetic("add", field, byte(1))),
                ])
    return fingerprint(
        [SLICE, SLICE], "bool",
        local(2, VECTOR, package_call("stdlib.to_vec", literal(b'["llmlang-verification-run/v2"'))),
        local(3, "u8", byte(1)), loop, emit("push_value", byte(93)),
        return_value(direct(check_id, "bool", [SLICE, SLICE], ["shared", "shared"], window(integer(2), integer(66)), data)),
    )


if __name__ == "__main__":
    print("3f6971a5", projector_body_hash())
    print("557e374a", guard_dispatch_body_hash())
    print("5afdaf52", field_bytes_hash())
    print("f6045add", verification_material_hash())
