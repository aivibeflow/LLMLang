"""Author ordinary F80 integral rounding over the canonical word operations."""


MODES = {
    "round_ties_even": (0, "roundevenl"),
    "floor": (1, "floorl"),
    "ceil": (2, "ceill"),
    "trunc": (3, "truncl"),
}

BODY = """{
    let mode = __MODE__u8;
    let head = f80::sign_exponent(value);
    let significand = f80::significand(value);
    let sign = head & 0x8000u16;
    let exponent = head & 0x7fffu16;
    let integer_bit = 0x8000000000000000u64;
    if exponent == 0x7fffu16 { return value; }
    if exponent != 0u16 && significand & integer_bit == 0u64 {
        return f80::from_words(0xffffu16, 0xc000000000000000u64);
    }
    if exponent >= 0x403eu16 { return value; }
    if exponent == 0u16 && significand == 0u64 { return value; }
    let directed_increment = (mode == 1u8 && sign != 0u16) || (mode == 2u8 && sign == 0u16);
    if exponent < 0x3fffu16 {
        if directed_increment || (mode == 0u8 && exponent == 0x3ffeu16 && significand > integer_bit) {
            return f80::from_words(sign | 0x3fffu16, integer_bit);
        }
        return f80::from_words(sign, 0u64);
    }
    let fractional_bits = (0x403eu16 - exponent) as U32;
    let unit = 1u64 << fractional_bits;
    let mask = unit - 1u64;
    let remainder = significand & mask;
    if remainder == 0u64 { return value; }
    let whole = significand & !mask;
    let half = unit >> 1u32;
    let tie_odd = remainder == half && whole & unit != 0u64;
    let increment = directed_increment || (mode == 0u8 && (remainder > half || tie_odd));
    if !increment { return f80::from_words(head, whole); }
    if whole > !0u64 - unit {
        return f80::from_words(sign | (exponent + 1u16), integer_bit);
    }
    f80::from_words(head, whole + unit)
}"""


def rounding_body(name):
    return BODY.replace("__MODE__", str(MODES[name][0]))


def rounding_rules(name):
    return [{
        "kind": "ensures",
        "predicate": (f"sign_exponent(result) == sign_exponent({name}(value))"
                      f" and significand(result) == significand({name}(value))"),
    }]


def declarations(namespace="libm"):
    for name, (_, alias) in MODES.items():
        contract = {"local": f"{name}_contract"}
        yield {"op": "put_contract", "id": contract["local"], "rules": rounding_rules(name)}
        yield {"op": "put_function", "id": name, "signature": "(value: F80) -> F80",
               "canonical_body": rounding_body(name), "provided_contract": contract}
        for exported in (f"{name}_f80", alias):
            interface = {"local": f"{exported}_api"}
            yield {"op": "put_interface", "id": interface["local"], "name": f"{namespace}.{exported}",
                   "public_contract": contract}
            yield {"op": "bind", "interface": interface, "implementation": {"local": name},
                   "expected_implementation": None}
