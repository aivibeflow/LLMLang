"""Author ordinary F80 integral rounding over the canonical word operations."""

from pathlib import Path


MODES = {
    "round_ties_even": (0, "roundevenl"),
    "floor": (1, "floorl"),
    "ceil": (2, "ceill"),
    "trunc": (3, "truncl"),
}

BODY = (Path(__file__).resolve().parents[2] / "src/server/upgrade/f80_integral.llm").read_text().strip()


def rounding_body(name):
    return BODY.replace("__MODE__", str(MODES[name][0]))


def rounding_rules(name):
    exact = (f"sign_exponent(result) == sign_exponent({name}(value))"
             f" and significand(result) == significand({name}(value))")
    exponent = "(sign_exponent(value) & 0x7fff)"
    # These four ranges cover all inputs and give the solver smaller exact checks.
    guards = (f"{exponent} < 0x3fff",
              f"{exponent} >= 0x3fff and {exponent} < 0x401e",
              f"{exponent} >= 0x401e and {exponent} < 0x403e",
              f"{exponent} >= 0x403e")
    return [{"kind": "ensures", "predicate": f"not ({guard}) or ({exact})"} for guard in guards]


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
