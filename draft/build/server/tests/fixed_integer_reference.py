"""Independently encode the three archived generic fixed-integer option bodies."""

from hashlib import sha256
import json

from bootstrap_decimal_reference import arithmetic, binding, return_value


def body_hash(operator):
    ast = {
        "encoding_version": 1,
        "body": {
            "callable_form": "fixed_integer_option",
            "parameters": ["T", "T"],
            "result": "T",
            "statements": [return_value(arithmetic(operator, binding(0), binding(1)))],
        },
    }
    encoded = json.dumps(ast, sort_keys=True, separators=(",", ":")).encode()
    return sha256(b"llmlang-semantic-ast/v1\0" + encoded).hexdigest()


if __name__ == "__main__":
    for name in ("add", "subtract", "multiply"):
        print(name, body_hash(name))
