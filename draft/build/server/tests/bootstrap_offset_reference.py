"""Independent BodyHash input for the bootstrap offset emitter."""

from bootstrap_decimal_reference import (
    arithmetic, binding, compare, guard, index, integer, local, return_value, scan, write_local,
)
from unified_size_spelling_e2e import digest


def literal(data):
    return dict(kind="byte_string", bytes=list(data), length=len(data))


def array(elements):
    return dict(kind="array_literal", length=len(elements), elements=elements)


def offset_hash(scanner, decimal, contract, refs):
    signatures = [
        dict(type_arguments=["u8"], parameters=["Sequence<U8>"], argument_roles=["shared"],
             result="Vector<U8>"),
        dict(type_arguments=["u8"], parameters=["&mut Vector<U8>", "Sequence<U8>"],
             argument_roles=["exclusive", "shared"], result="Unit"),
    ]
    def token(data, start=binding(4)):
        return scan(binding(0), start, data, scanner, contract)

    def consume(*tokens):
        return [write_local(4, token(data)) for data in tokens]

    def number(slot):
        return write_local(4, dict(kind="direct_call", arguments=[binding(0), binding(4), binding(slot)],
                           reference=dict(impl_hash=decimal, required_contract_hash=contract),
                           signature=dict(parameters=["Sequence<U8>", "usize", "MutSequence<U8>"],
                                          argument_roles=["shared", "value", "exclusive"], result="usize")))

    def package_call(slot, args):
        return dict(kind="package_call", reference=refs[slot], signature=signatures[slot], arguments=args)

    def append(value):
        return dict(kind="discard", value=package_call(1, [binding(6), value]))

    def word(slot):
        return array([integer(ord("c"), "u8"), *(index(binding(slot), integer(i)) for i in range(4))])

    def byte(value):
        return integer(value, "u8")

    return digest("llmlang-semantic-ast/v1", dict(encoding_version=1, body=dict(
        parameters=["Sequence<U8>"], result="Vector<U8>", statements=[
            *(local(slot, "[U8; 4]", array([byte(0)] * 4)) for slot in (1, 2, 3)),
            local(4, "usize", token(b"{", integer(0))),
            local(5, "u8", byte(0)),
            dict(kind="while", condition=compare("less", binding(5), byte(2)),
                 measure=dict(counter=5, bound=byte(2), direction="increment_to_bound"),
                 body=[
                     *consume(b"if"),
                     dict(kind="if", condition=compare("equal", binding(5), byte(0)),
                          then_branch=consume(b"index", b"<", b"0_i32"),
                          else_branch=[number(1), *consume(b"<", b"index")]),
                     *consume(b"{", b"return", b"-", b"1_i32", b";", b"}"),
                     write_local(5, arithmetic("add", binding(5), byte(1))),
                 ]),
            *consume(b"return"), number(2), *consume(b"+", b"index", b"*"),
            number(3), *consume(b";", b"}", b""),
            guard(compare("not_equal", binding(4), dict(kind="slice_len", operand=binding(0))),
                  return_value(package_call(0, [literal(b"")]))),
            local(6, "Vector<U8>", package_call(0, [literal(bytes.fromhex("4c53580170000000006300000000"))])),
            append(literal(bytes.fromhex("3c000100006202060000"))),
            append(literal(bytes.fromhex("63ffffffff7204000000"))),
            append(word(1)),
            append(literal(bytes.fromhex("3c0600000062070b0000"))),
            append(literal(bytes.fromhex("63ffffffff7209000000"))),
            append(word(2)),
            append(word(3)),
            append(literal(bytes.fromhex("2a000c00002b0b0d0000"))),
            return_value(binding(6)),
        ],
    )))
