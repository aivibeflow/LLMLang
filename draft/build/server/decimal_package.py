"""Publish ordinary LLMLang helpers for decimal ASCII representation."""

import argparse
import json
from pathlib import Path

from mcp_client import connect_http


PACKAGE = "decimal"
VERSION = "0.1.0"
EDITION = "2.5.8.1.1"
DIGITS = f"{PACKAGE}.Digits"
POWERS = range(19, -1, -1)


def digit_name(power):
    return f"digit_{power:02}"


def digit_formula(power, suffix=""):
    def quotient(exponent):
        return "value" if exponent == 0 else f"(value / {10**exponent}{suffix})"

    if power == 19:
        return f"{quotient(power)} + 48{suffix}"
    return f"{quotient(power)} - {quotient(power + 1)} * 10{suffix} + 48{suffix}"


DIGITS_BODY = (
    "{\n    record::decimal::Digits {\n"
    + "".join(f"        {digit_name(power)}: ({digit_formula(power, 'u64')}) as U8,\n"
              for power in POWERS)
    + "    }\n}"
)
DIGITS_CONTRACT = (
    "record_result("
    + ", ".join(f"{digit_name(power)} = {digit_formula(power)}" for power in POWERS)
    + ")"
)

WRITE_DIGITS_BODY = """{
    let capacity = slice::len(dst);
    if capacity < 20 { return capacity; }
    let ascii = [
""" + "".join(
    "        " + ", ".join(f"digits.{digit_name(power)}" for power in range(first, first - 5, -1))
    + ",\n" for first in (19, 14, 9, 4)
) + """    ];
    let mut first: Usize = 0;
    while first < 19 && ascii[first] == 48u8 {
        first += 1;
    }
    let start: Usize = capacity - (20 - first);
    let mut end: Usize = start;
    while first < 20 {
        dst[end] = ascii[first];
        first += 1;
        end += 1;
    }
    start
}"""

WRITE_BODY = "{ decimal::write_digits(dst, decimal::digits(value)) }"
WRITE_CONTRACT = "writes_trimmed_record_suffix(dst, digits, 48)"

TO_STRING_BODY = """{
    let mut buffer = [0u8; 20];
    let start = decimal::write(&mut buffer, value);
    let digits = &buffer[start..];
    let mut owner: Allocation<U8> = allocation::values(slice::len(digits));
    for digit in digits {
        if let Err(_) = allocation::push(&mut owner, *digit) { builtin::trap(); }
    }
    match allocation::into_utf8(owner) {
        Ok(text) => text,
        Err(_) => builtin::trap(),
    }
}"""


def local(identifier):
    return {"local": identifier}


def declarations(version=VERSION, body=DIGITS_BODY, predicate=DIGITS_CONTRACT, *,
                 builtin_version=None, suffix_body=WRITE_DIGITS_BODY, include_text=False):
    def function(name, signature, canonical_body, contract):
        interface = local(f"{name}_interface")
        return [
            {"op": "put_function", "id": name, "signature": signature,
             "canonical_body": canonical_body, "provided_contract": local(contract)},
            {"op": "put_interface", "id": interface["local"], "name": f"{PACKAGE}.{name}",
             "public_contract": local(contract)},
            {"op": "bind", "interface": interface, "implementation": local(name),
             "expected_implementation": None},
        ]

    return [
        *([{"op": "set_version", "version": version, "expected_version": None}] if version else []),
        *([{"op": "pin_dependency", "name": "builtin", "version": builtin_version,
            "expected_version": None}] if builtin_version else []),
        {"op": "put_structure", "id": "digits_type", "name": DIGITS, "parents": [],
         "fields": [{"name": digit_name(power), "type": "U8"} for power in POWERS],
         "copy_policy": "copyable"},
        {"op": "bind_structure", "name": DIGITS, "structure": local("digits_type"),
         "expected_structure": None},
        {"op": "put_contract", "id": "digits_contract", "rules": [
            {"kind": "ensures", "predicate": predicate},
        ]},
        {"op": "put_contract", "id": "suffix_contract", "rules": [
            {"kind": "ensures", "predicate": WRITE_CONTRACT},
        ]},
        {"op": "put_contract", "id": "plain", "rules": []},
        *function("digits", f"(value: U64) -> Structure<{DIGITS}>", body, "digits_contract"),
        *function("write_digits", f'(dst: "&mut [U8]", digits: Structure<{DIGITS}>) -> Usize',
                  suffix_body, "suffix_contract"),
        *function("write", '(dst: "&mut [U8]", value: U64) -> Usize', WRITE_BODY, "plain"),
        *(function("to_string", "(value: U64) -> Text", TO_STRING_BODY, "plain")
          if builtin_version or include_text else []),
    ]


def stdlib_decimal_declarations():
    """Author the decimal helpers alongside the standard owning text API."""
    names = {
        "digits": "decimal_digits",
        "write_digits": "write_decimal_digits",
        "write": "write_decimal",
        "to_string": "to_string",
    }
    # The author below creates a standalone package for isolated proof
    # fixtures. The standard library already has a version and a builtin pin.
    for original in declarations(None, include_text=True):
        operation = dict(original)
        if operation["op"] == "put_contract" and operation["id"] == "plain":
            operation["id"] = "decimal_plain"
        for field in ("public_contract", "provided_contract"):
            if operation.get(field) == local("plain"):
                operation[field] = local("decimal_plain")
        if operation["op"] == "put_structure" or operation["op"] == "bind_structure":
            operation["name"] = "stdlib.DecimalDigits"
        if operation["op"] == "put_interface":
            name = operation["name"].split(".")[-1]
            operation["name"] = "stdlib." + names[name]
        signature = operation.get("signature")
        if signature:
            operation["signature"] = signature.replace(DIGITS, "stdlib.DecimalDigits")
        body = operation.get("canonical_body")
        if body:
            body = body.replace("record::decimal::Digits", "record::stdlib::DecimalDigits")
            for old, new in names.items():
                body = body.replace(f"decimal::{old}(", f"stdlib::{new}(")
            if operation["id"] == "to_string":
                body = body.replace(
                    "for digit in digits {\n"
                    "        if let Err(_) = allocation::push(&mut owner, *digit) { builtin::trap(); }\n"
                    "    }",
                    "if !stdlib::append_bytes(&mut owner, digits) { builtin::trap(); }",
                )
            operation["canonical_body"] = body
        yield operation


def author(call, version=VERSION, body=DIGITS_BODY, predicate=DIGITS_CONTRACT, *,
           builtin_version=None, suffix_body=WRITE_DIGITS_BODY):
    workspace = call("create_package", {"name": PACKAGE, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    edited = call("apply_change_set", {
        "workspace_id": workspace_id, "expected_revision": workspace["revision"],
        "idempotency_key": version,
        "operations": declarations(version, body, predicate, builtin_version=builtin_version,
                                   suffix_body=suffix_body),
    })
    return {"workspace_id": workspace_id, "expected_revision": edited["revision"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--url", default="http://127.0.0.1:8765/mcp")
    args = parser.parse_args()
    with connect_http(args.url) as client:
        def call(name, arguments):
            result = client.call_tool(name, arguments)
            if result.get("isError", False):
                raise RuntimeError(result)
            return result["structuredContent"]

        builtin = Path(__file__).resolve().parents[2] / "packages" / "builtin"
        imported = call("import_package", {"path": str(builtin)})
        print(json.dumps(call("commit_workspace", author(call, builtin_version=imported["version"]))))


if __name__ == "__main__":
    main()
