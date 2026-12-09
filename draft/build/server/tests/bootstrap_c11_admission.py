"""Derive fixture admissions from the pinned v24 source checks."""

import json
from pathlib import Path


LEGACY_ENVELOPE = "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5"
LEGACY_SPAN = "b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06"
LEGACY_VALIDATOR = "460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db"


def before(body, marker):
    first, separator, _ = body.partition(marker)
    if not separator:
        raise ValueError(f"missing pinned source marker: {marker}")
    return first


def remove(body, start, stop):
    head = before(body, start)
    tail = body[len(head):]
    skipped = before(tail, stop)
    return head + tail[len(skipped):]


def boolean_result(body):
    return body.replace('return stdlib::to_vec(b"")', "return false").strip()


def admissions(compiler):
    rows = {row["implHash"]: row["canonicalBody"]
            for row in json.loads((Path(compiler) / "functions.json").read_bytes())}
    span = before(rows[LEGACY_SPAN], "    let mut offset_name") + "    true\n}"

    validator = remove(rows[LEGACY_VALIDATOR], "    let mut output", "    let shape")
    validator = remove(validator, "            stdlib::extend_from_slice(output, &token", "        } else {")
    validator = remove(validator, "            let lowered", "        }\n        if source")
    validator = remove(validator, "        let spacing", "    }\n    if call(").rstrip()
    if not validator.endswith("    output\n}"):
        raise ValueError("unexpected validator result")
    validator = validator.removesuffix("    output\n}") + "    true\n}"
    return boolean_result(span), boolean_result(validator)


def row_admission(compiler, span, validator):
    rows = {row["implHash"]: row["canonicalBody"]
            for row in json.loads((Path(compiler) / "functions.json").read_bytes())}
    source = before(rows[LEGACY_ENVELOPE], "    if source_mode == 4 {\n        if source_signature")
    source = remove(source, "    let platform_ok =", "    if offset != length")
    source = source.replace("!platform_ok",
        "starts[4] != ends[4] || starts[5] != ends[5]")
    source += f"""    if source_mode == 1 {{
        return source_signature == b"(input: ByteSlice, count: I32) -> I32"
            && slice::len(links) == 256
            && implementation != &links[..64] && implementation != &links[128..192]
            && call("{span}", "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509", body, links);
    }}
    if source_mode == 2 {{
        return source_signature == b"(input: ByteSlice, callee_arity: U8) -> Bool"
            && call("{validator}", "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509", body, links);
    }}
    false
}}"""
    return boolean_result(source)
