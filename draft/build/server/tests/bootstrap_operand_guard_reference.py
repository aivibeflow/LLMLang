"""Encode the exact pre- and post-repin four-byte guard independently."""

from bootstrap_decimal_reference import (
    BYTE_SLICE, PARAMETERS, arithmetic, binding, compare, guard, integer, local,
    return_value, scan, write_local,
)
from bootstrap_length_reference import fingerprint


def operand_guard_hash(scanner, contract, *, stored=False):
    source, result, length, at, opened = map(binding, range(5))
    counter = 5 if stored else 4
    slot = binding(counter)
    delimiter = binding(counter + 2)
    joined = 1 << 31

    def length_of(operand):
        return dict(kind="slice_len", operand=operand)

    def literal(token):
        return dict(kind="byte_string", length=len(token), bytes=list(token))

    def call(position, token):
        if not isinstance(token, bytes):
            expr = scan(source, position, b"")
            expr["arguments"][2] = token
        else:
            expr = scan(source, position, token)
        expr["reference"] = dict(impl_hash=scanner, required_contract_hash=contract)
        return expr

    def advance(token):
        return write_local(3, call(at, token))

    def counted(stop, *statements):
        return dict(kind="while", condition=compare("less", slot, integer(stop)),
                    measure=dict(counter=counter, bound=integer(stop), direction="increment_to_bound"),
                    body=[*statements, write_local(counter, arithmetic("add", slot, integer(1)))])

    def condition(test, when_true, otherwise):
        return dict(kind="if", condition=test, then_branch=when_true, else_branch=otherwise)

    def alternatives(first_id, first_token, second_token):
        first = binding(first_id)
        def write(value):
            return dict(kind="assign", place=dict(kind="element", base=result, index=slot), value=integer(value, "u8"))
        return (
            local(first_id, "usize", call(at, first_token)),
            condition(compare("less_or_equal", first, length), [write(0), write_local(3, first)],
                      [write(1), advance(second_token)]),
        )

    def joined_token(token):
        return [dict(kind="temp_let", id=joined, ty=BYTE_SLICE, initializer=literal(token))]

    statements = [
        local(2, "usize", length_of(source)),
        guard(compare("not_equal", length_of(result), integer(4)), return_value(dict(kind="bool", value=False))),
        local(3, "usize", call(integer(0), b"{")),
        advance(b"if"),
    ]
    names = list(alternatives(counter + 1, b"length", b"capacity"))
    if stored:
        canonical = compare("less_or_equal", opened, length)
        statements.extend([
            local(4, "usize", call(at, b"(")),
            condition(canonical, [write_local(3, opened)], []),
        ])
        names.append(condition(compare("equal", slot, integer(1)),
                               [condition(canonical, [advance(b")")], [])], []))
        digits = [condition(canonical, list(alternatives(8, b"0i32", b"1i32")),
                            list(alternatives(9, b"0_i32", b"1_i32")))]
    else:
        digits = alternatives(7, b"0_i32", b"1_i32")
    statements.extend([
        local(counter, "usize", integer(0)),
        counted(2, *names,
                condition(compare("equal", slot, integer(0)), joined_token(b"<"), joined_token(b"{")),
                local(counter + 2, BYTE_SLICE, binding(joined)), advance(delimiter)),
        counted(4, advance(b"return"), *digits, advance(b";"), advance(b"}")),
        return_value(compare("equal", call(at, b""), length)),
    ])

    return fingerprint([BYTE_SLICE, PARAMETERS[-1]], "bool", *statements)
