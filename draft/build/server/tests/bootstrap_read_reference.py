"""Independent canonical projection of the bootstrap read emitter."""

from bootstrap_decimal_reference import (
    arithmetic, binding, cast, compare, guard, index, integer, local, logical, return_value, scan, write_local,
)
from bootstrap_offset_reference import array, literal
from unified_size_spelling_e2e import digest

TABLE = (
    b"{ if offset < 0_i32 { return <fallback> ; } let index = offset as USize ; "
    b"if index >= slice :: len ( input ) { return <fallback> ; } "
    b"return input [ index ] as I32 ; }"
).split() + [b""]


def read_hash(scanner, decimal, contract, refs):
    buf, tokens, length, at, slot, fallback, seen, expected, minus, negative, start, value, magnitude, bits = (
        binding(i) for i in range(14)
    )
    token = lambda word: scan(buf, at, word, scanner, contract)
    token_binding = {**token(b""), "arguments": [buf, at, expected]}
    exact_decimal = dict(kind="direct_call", arguments=[buf, start, value],
                         reference=dict(impl_hash=decimal, required_contract_hash=contract),
                         signature=dict(parameters=["Sequence<U8>", "usize", "MutSequence<U8>"],
                                        argument_roles=["shared", "value", "exclusive"], result="usize"))
    clone = dict(type_arguments=["u8"], parameters=["Sequence<U8>"], argument_roles=["shared"],
                 result="Vector<U8>")
    append = dict(type_arguments=["u8"], parameters=["&mut Vector<U8>", "Sequence<U8>"],
                  argument_roles=["exclusive", "shared"], result="Unit")

    def clone_bytes(data):
        return dict(kind="package_call", reference=refs[0], signature=clone, arguments=[literal(data)])

    def append_to_frame(data):
        return dict(kind="discard", value=dict(kind="package_call", reference=refs[1], signature=append,
                                               arguments=[binding(14), data]))

    def slice_len(operand):
        return dict(kind="slice_len", operand=operand)

    def byte(n):
        return integer(n, "u8")

    def shift(operand, count, *, left=False):
        return dict(kind="word_shift", left_shift=left, operand=operand, count=count)

    def part(i):
        widened = cast("u64", "i64", cast("u8", "u64", index(value, integer(i))))
        return shift(widened, 24 - 8 * i, left=True) if i < 3 else widened

    folded = part(0)
    for i in range(1, 4):
        folded = logical("bitwise_or", folded, part(i))
    signed = arithmetic("subtract", dict(kind="i64", value=0), magnitude)
    raw = cast("u64", "u32", cast("i64", "u64", signed))
    split = array([cast("u32", "u8", shift(bits, n) if n else bits) for n in (24, 16, 8, 0)])
    reject = return_value(clone_bytes(b""))
    temp = 1 << 31
    choose_start = dict(kind="if", condition=negative,
                        then_branch=[dict(kind="temp_let", id=temp, ty="usize", initializer=minus)],
                        else_branch=[dict(kind="temp_let", id=temp, ty="usize", initializer=at)])
    fallback_steps = [
        local(8, "usize", token(b"-")),
        local(9, "bool", compare("less_or_equal", minus, length)),
        choose_start, local(10, "usize", binding(temp)),
        local(11, "[U8; 4]", array([byte(0)] * 4)),
        write_local(3, exact_decimal),
        dict(kind="if", condition=negative, else_branch=[], then_branch=[
            local(12, "i64", folded), local(13, "u32", raw), write_local(11, split),
        ]),
        guard(logical("logical_and", seen, compare("not_equal", fallback, value)), reject),
        write_local(5, value), write_local(6, dict(kind="bool", value=True)),
    ]
    windows = [dict(kind="range_slice", base=literal(entry), start=integer(0)) for entry in TABLE]
    statements = [
        local(1, f"[Sequence<U8>; {len(TABLE)}]", array(windows)),
        local(2, "usize", slice_len(buf)),
        local(3, "usize", integer(0)),
        local(4, "usize", integer(0)),
        local(5, "[U8; 4]", array([byte(0)] * 4)),
        local(6, "bool", dict(kind="bool", value=False)),
        dict(kind="while", condition=compare("less", slot, slice_len(tokens)),
             measure=dict(counter=4, bound=slice_len(tokens), direction="increment_to_bound"),
             body=[
                 local(7, "Sequence<U8>", index(tokens, slot)),
                 dict(kind="if", condition=compare("equal", expected, literal(b"<fallback>")),
                      then_branch=fallback_steps, else_branch=[write_local(3, token_binding)]),
                 guard(compare("greater", at, length), reject),
                 write_local(4, arithmetic("add", slot, integer(1))),
             ]),
        guard(compare("not_equal", at, length), reject),
        local(14, "Vector<U8>", clone_bytes(bytes.fromhex("4c53520270000000007001000000"))),
        append_to_frame(array([byte(ord("c")), *(index(fallback, integer(i)) for i in range(4))])),
        append_to_frame(literal(bytes.fromhex("4700010200"))),
        return_value(binding(14)),
    ]
    return digest("llmlang-semantic-ast/v1", dict(encoding_version=1, body=dict(
        parameters=["Sequence<U8>"], result="Vector<U8>", statements=statements,
    )))


def quoted_hash(scanner, contract):
    buf, start, expected, length, at = map(binding, range(5))
    add = lambda count: arithmetic("add", at, integer(count))
    check = [
        compare("greater", at, length),
        compare("less", arithmetic("subtract", length, at), integer(65)),
        compare("not_equal", index(buf, add(64)), integer(34, "u8")),
        compare("not_equal", dict(kind="range_slice", base=buf, start=at, end=add(64)), expected),
    ]
    disjunction = check[0]
    for right in check[1:]:
        disjunction = logical("logical_or", disjunction, right)
    return digest("llmlang-semantic-ast/v1", dict(encoding_version=1, body=dict(
        parameters=["Sequence<U8>", "usize", "Sequence<U8>"], result="usize",
        statements=[
            local(3, "usize", dict(kind="slice_len", operand=buf)),
            local(4, "usize", scan(buf, start, b'"', scanner, contract)),
            guard(disjunction, return_value(arithmetic("add", length, integer(1)))),
            return_value(add(65)),
        ],
    )))
