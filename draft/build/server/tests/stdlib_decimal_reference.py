"""Independently encode the archived DecimalDigits constructor and composition."""

from bootstrap_decimal_reference import arithmetic, binding, integer, return_value
from stdlib_vector_reference import digest


RECORD_TYPE = "0704a5da3b5c5109d302c5f627cef74c509602d4536b0fc7907f0bb7b396b63a"
CONSTRUCTOR = "9d5c2d551c6ef2bc1c1114da27fab94e53e29b302d5250751727eff21a265f1d"
CONSTRUCTOR_CONTRACT = "7acae13825412d0d98d8332c2dd50b2339bfc4d554834df08611aeb393b0a2f7"
WRITER = "45e131cf8d505ee46648823a68726e9e23516321bc9dafb952566985965cfcb4"
WRITER_CONTRACT = "40c9a35a794d8f2f0ced272f2fb4c5f4653fee5c9e72d85bc9dd7273a8aaa3e7"


def quotient(power):
    """Represent division by a positive power of ten."""
    return arithmetic("divide", binding(0), integer(10**power, "u64")) if power else binding(0)


def call(implementation, contract, parameters, result, arguments):
    """Represent an exact archived record call."""
    return {
        "kind": "interface_call",
        "reference": {"impl_hash": implementation, "required_contract_hash": contract},
        "signature": {"parameters": parameters, "result": result},
        "arguments": arguments,
    }


def body_hashes():
    """Encode the record literal and nested exclusive call independently."""
    fields = []
    for power in reversed(range(20)):
        digit = quotient(power)
        if power < 19:
            digit = arithmetic("subtract", digit, arithmetic("multiply", quotient(power + 1), integer(10, "u64")))
        fields.append({
            "name": f"digit_{power:02}", "ty": "u8",
            "value": {"kind": "integer_conversion", "source": "u64", "target": "u8", "mode": "proof",
                      "operand": arithmetic("add", digit, integer(48, "u64"))},
        })
    record = f"Record_{RECORD_TYPE}"
    constructor = {"kind": "record_literal", "type_hash": RECORD_TYPE, "fields": fields}
    inner = call(CONSTRUCTOR, CONSTRUCTOR_CONTRACT, ["u64"], record, [binding(1)])
    wrapper = call(WRITER, WRITER_CONTRACT, ["MutSequence<U8>", record], "usize", [binding(0), inner])
    wrapper["argument_roles"] = ["exclusive", "value"]
    bodies = {
        "decimal_digits": {"parameters": ["u64"], "result": record, "statements": [return_value(constructor)]},
        "write_decimal": {"parameters": ["MutSequence<U8>", "u64"], "result": "usize",
                          "statements": [return_value(wrapper)]},
    }
    return {name: digest("llmlang-semantic-ast/v1", {"encoding_version": 1, "body": body})
            for name, body in bodies.items()}


if __name__ == "__main__":
    for name, body_hash in body_hashes().items():
        print(name, body_hash)
