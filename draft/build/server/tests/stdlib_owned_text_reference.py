"""Independently encode the three owned-text bodies with archived call identities."""

from bootstrap_decimal_reference import binding, integer, local, return_value
from bootstrap_length_reference import CONTRACT
from stdlib_vector_reference import TRAP_SIGNATURE, digest

APPEND_BYTES = "b23280508fb94aa9e484831ecc5b76f51b1895066df417c0315121ff3dfb327b"
APPEND_BYTES_CONTRACT = "531a0d6392db57590c802b73207d45fad215f9df1dd2465c4cd1b0b9d9a4f127"
PUSH_STR = "a7cedd432820a5eef73152cf93c25973a5bd635d07a83ca0c1671559a97f4215"
PUSH_STR_CONTRACT = "d3ce7cd882347edc8e9e8edde3542f443991975eada82669772ff9dbb67fe2ce"


def call(pin, contract, parameters, result, arguments):
    """Encode the exact local call with an exclusive target and shared input."""
    return {
        "kind": "interface_call", "reference": {"impl_hash": pin, "required_contract_hash": contract},
        "signature": {"parameters": parameters, "result": result},
        "argument_roles": ["exclusive", "shared"], "arguments": [binding(arg) for arg in arguments],
    }


def trap():
    """Retain the portable abort requirement and its original signature."""
    interface = digest("llmlang-server-interface-v2", {
        "name": "builtin.trap", "public_contract_hash": CONTRACT, "function_signature_hash": TRAP_SIGNATURE,
    })
    return {"kind": "package_call", "reference": {
        "package_slot": "builtin", "qualified_interface": "builtin.trap",
        "required_interface_hash": interface, "required_contract_hash": CONTRACT,
        "function_signature_hash": TRAP_SIGNATURE,
    }}


def transfer(append):
    """Represent a copy or append through a single live allocation owner."""
    source, view, owner, accepted = (1, 2, 3, 4) if append else (0, 1, 2, 3)
    length = {"kind": "slice_len", "operand": binding(view)}
    allocation = ({"kind": "text_take_bytes", "operand": binding(0), "role": "exclusive"}
                  if append else {"kind": "allocation_values", "capacity": length})
    statements = [
        local(view, "Sequence<U8>", {"kind": "text_bytes", "operand": binding(source), "role": "shared"}),
        local(owner, "Allocation<U8>", allocation),
    ]
    if append:
        statements.append({"kind": "allocation_reserve", "owner": binding(owner),
                           "additional": length, "role": "exclusive"})
    copy = call(APPEND_BYTES, APPEND_BYTES_CONTRACT, ["&mut Allocation<U8>", "Sequence<U8>"],
                "bool", [owner, view])
    statements.append({"kind": "if", "condition": {"kind": "logical_not", "operand": copy},
                       "then_branch": [trap()], "else_branch": []})
    success = ({"kind": "assign", "place": {"kind": "dereference", "operand": binding(0)},
                "value": binding(accepted)} if append else return_value(binding(accepted)))
    statements.append({"kind": "match", "scrutinee": {
        "kind": "allocation_into_utf8", "owner": owner, "role": "move", "result": "Result<Text, Allocation<U8>>",
    }, "arms": [
        {"pattern": {"kind": "ok", "payload": {"kind": "binding", "id": accepted}}, "statements": [success]},
        {"pattern": {"kind": "err", "payload": {"kind": "wildcard"}}, "statements": [trap()]},
    ]})
    return {"kind": "append_utf8_owner" if append else "copy_utf8_owner",
            "parameters": ["&mut Text", "Utf8"] if append else ["Utf8"],
            "result": "Unit" if append else "Text", "statements": statements}


def body_hashes():
    """Return one exact comparison hash per original text provider."""
    push_char = {"kind": "append_utf8_char", "parameters": ["&mut Text", "Char"], "result": "Unit",
                 "statements": [
        local(2, "[U8; 4]", {"kind": "array_literal", "length": 4, "elements": [integer(0, "u8")] * 4}),
        local(3, "Utf8", {"kind": "text_encode_scalar", "value": binding(1), "buffer": binding(2),
                          "role": "exclusive"}),
        {"kind": "discard", "value": call(PUSH_STR, PUSH_STR_CONTRACT, ["&mut Text", "Utf8"], "Unit", [0, 3])},
    ]}
    return {name: digest("llmlang-semantic-ast/v1", {"encoding_version": 1, "body": body})
            for name, body in {"to_owned": transfer(False), "push_str": transfer(True), "push_char": push_char}.items()}


if __name__ == "__main__":
    for name, hash_ in body_hashes().items():
        print(name, hash_)
