"""Independently encode the archived field-type renderer's comparison body."""

from bootstrap_decimal_reference import arithmetic, binding, compare, guard, integer, local, logical, return_value
from bootstrap_length_reference import CONTRACT, fingerprint
from bootstrap_prefix_reference import SLICE, VECTOR, literal, package_call

FIELD = "49990f8e8880d104d1dbb6e0ab15953b4729c50f6143494ee2b44e049dd89c89"
HEX = "a4a69c6cb551d3c3675afeae00a15f7e6c730d00656da5b21c37ad2bcbbcbf2c"


def direct(pin, result, parameters, roles, *arguments):
    """Encode a local call with its exact implementation, contract and operand roles."""
    return dict(kind="direct_call", reference=dict(impl_hash=pin, required_contract_hash=CONTRACT),
                signature=dict(parameters=parameters, argument_roles=roles, result=result),
                arguments=list(arguments))


def body_hash():
    """Encode packed-field extraction, both branches and ordered writes."""
    source, field, start, end, value, output = map(binding, range(6))

    def mask(operand, bits):
        return logical("bitwise_and", operand, integer(bits, "u64"))

    def shift(count):
        return dict(kind="word_shift", left_shift=False, operand=field, count=count)

    def to_index(word):
        return dict(kind="integer_conversion", source="u64", target="usize", mode="proof", operand=word)

    def append(operand):
        return dict(kind="discard", value=package_call("stdlib.extend_from_slice", output, operand))

    def tag(value):
        return compare("equal", mask(field, 255), integer(value, "u64"))

    empty = package_call("stdlib.to_vec", literal(b""))
    literals = compare("equal", value, literal(b"Bool"))
    for spelling in (b"I32", b"U8", b"U64"):
        literals = logical("logical_or", literals, compare("equal", value, literal(spelling)))
    quote = dict(kind="discard", value=package_call("stdlib.push_value", output, integer(34, "u8")))
    return fingerprint(
        [SLICE], VECTOR,
        local(1, "u64", direct(FIELD, "u64", [SLICE, "usize"], ["shared", "value"], source, integer(0))),
        local(2, "usize", to_index(mask(shift(8), 65535))),
        local(3, "usize", arithmetic("add", start, to_index(shift(24)))),
        guard(compare("not_equal", end, dict(kind="slice_len", operand=source)), return_value(empty)),
        local(4, SLICE, dict(kind="range_slice", base=source, start=start, end=end)),
        local(5, VECTOR, empty),
        dict(kind="if", condition=logical("logical_and", tag(10), literals), then_branch=[quote, append(value), quote],
             else_branch=[dict(kind="if",
                               condition=logical("logical_and", tag(34), direct(HEX, "bool", [SLICE], ["shared"], value)),
                               then_branch=[append(literal(b'{"constant_hash":"')), append(value), append(literal(b'"}'))],
                               else_branch=[])]),
        return_value(output),
    )


if __name__ == "__main__":
    print(body_hash())
