"""Ordinary libm implementations for exact narrowing from an integral F80."""

WIDTHS = (8, 16, 32, 64)
CHECKED_POSTCONDITION = "checked_integral_conversion(value, result)"


def cast(word, operand):
    width = int(word[1:])
    if width == 64:
        return f"{operand} as I64" if word == "I64" else operand
    narrowed = f"{operand} as U{width}"
    return f"({narrowed}) as {word}" if word.startswith("I") else narrowed


def checked_body(word):
    width = int(word[1:])
    signed = word.startswith("I")
    body = [
        "{",
        "    let significand = f80::significand(value);",
        f"    if significand == 0u64 {{ return Some(0{word.lower()}); }}",
        "    let head = f80::sign_exponent(value);",
        "    let negative = head & 0x8000u16 != 0u16;",
    ]
    if not signed:
        body.append("    if negative { return None; }")
    body.extend([
        "    let exponent = head & 0x7fffu16;",
        "    if exponent < 0x3fffu16 || exponent > 0x403eu16 { return None; }",
    ])
    if word == "I64":
        # At exponent 63, the only representable signed value is I64::MIN.
        body.extend([
            "    if exponent == 0x403eu16 {",
            "        if negative && significand == 0x8000000000000000u64 {",
            "            return Some(0x8000000000000000u64 as I64);",
            "        }",
            "        return None;",
            "    }",
        ])
    body.extend([
        "    let shift = 0x403eu16 - exponent;",
        "    let magnitude = significand >> shift;",
        "    if (magnitude << shift) != significand { return None; }",
    ])
    if signed:
        limit = 1 << (width - 1)
        body.append("    if negative {")
        if width < 64:
            body.append(f"        if magnitude > {limit}u64 {{ return None; }}")
        body.extend([
            "        let encoded = (magnitude ^ 0xffffffffffffffffu64) + 1u64;",
            f"        return Some({cast(word, 'encoded')});",
            "    }",
        ])
        if width < 64:
            body.append(f"    if magnitude >= {limit}u64 {{ return None; }}")
    elif width < 64:
        body.append(f"    if magnitude >= {1 << width}u64 {{ return None; }}")
    return "\n".join([*body, f"    Some({cast(word, 'magnitude')})", "}"])


def proof_body(word):
    return f"""{{
    let head = f80::sign_exponent(value);
    let exponent = head & 0x7fffu16;
    if exponent < 0x3fffu16 {{ return 0{word.lower()}; }}
    let shift = (0x007eu16 - (exponent & 63u16)) & 63u16;
    let magnitude = f80::significand(value) >> shift;
    if head & 0x8000u16 != 0u16 {{
        let encoded = (magnitude ^ 0xffffffffffffffffu64) + 1u64;
        return {cast(word, 'encoded')};
    }}
    {cast(word, 'magnitude')}
}}"""


def implementations():
    for family in ("U", "I"):
        for width in WIDTHS:
            word = f"{family}{width}"
            suffix = word.lower()
            yield f"to_{suffix}_f80", word, proof_body(word), [
                {"kind": "requires", "predicate": f"fits_{suffix}(value)"},
                {"kind": "ensures", "predicate": "exact(value, result)"},
            ]
            yield f"try_to_{suffix}_f80", f"Option<{word}>", checked_body(word), [
                {"kind": "ensures", "predicate": CHECKED_POSTCONDITION},
            ]


def declarations(package="libm"):
    for name, result, body, rules in implementations():
        contract = {"local": f"{name}_contract"}
        interface = {"local": f"{name}_api"}
        yield {"op": "put_contract", "id": contract["local"], "rules": rules}
        yield {"op": "put_function", "id": name, "signature": f"(value: F80) -> {result}",
               "canonical_body": body, "provided_contract": contract}
        yield {"op": "put_interface", "id": interface["local"], "name": f"{package}.{name}",
               "public_contract": contract}
        yield {"op": "bind", "interface": interface, "implementation": {"local": name},
               "expected_implementation": None}
