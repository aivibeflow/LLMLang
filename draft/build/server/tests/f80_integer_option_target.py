"""Publish an ordinary F80 conversion with a tagged integer result contract."""

from fp8_widening_target import declare
from mcp_e2e import apply_request, scope


def checked_u64_source():
    lines = [
        "{",
        "    let significand = f80::significand(value);",
        "    if significand == 0u64 { return Some(0u64); }",
        "    let head = f80::sign_exponent(value);",
        "    if head & 0x8000u16 != 0u16 { return None; }",
        "    let exponent = head & 0x7fffu16;",
        "    if exponent < 0x3fffu16 || exponent > 0x403eu16 { return None; }",
        "    let shift = 0x403eu16 - exponent;",
    ]
    def shift_bits(value, stem, operator):
        for step in (32, 16, 8, 4, 2, 1):
            name = f"{stem}_{step}"
            lines.append(f"    let {name} = if shift & {step}u16 != 0u16 "
                         f"{{ {value} {operator} {step} }} else {{ {value} }};")
            value = name
        return value

    magnitude = shift_bits("significand", "right", ">>")
    rebuilt = shift_bits(magnitude, "left", "<<")
    lines.extend([f"    if {rebuilt} != significand {{ return None; }}",
                  f"    Some({magnitude})", "}"])
    return "\n".join(lines)


def check_f80_integer_option(client):
    source = checked_u64_source()
    signature = "(value: F80) -> Option<U64>"
    rules = [{"kind": "ensures", "predicate": "checked_integral_conversion(value, result)"}]
    version = {"op": "set_version", "version": "1", "expected_version": None}

    def author(name, body, conditions):
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        return client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, name,
            [version, *declare("try_integer", signature, body, conditions)],
        ))

    exact = author("f80_integer_option", source, rules)
    report = client.call("verify_workspace", scope(exact))["report"]
    checks = [
        row for row in report["report"]["floating_checks"]
        if row["implementation_hash"] == exact["identities"]["try_integer"]
    ]
    assert report["ok"] and {row["kind"] for row in checks} == {
        "body_conformance", "public_refinement",
    }, report
    assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions") for row in checks), checks
    client.call("commit_workspace", scope(exact))

    fractional = source.replace("left_1 != significand", "left_1 == significand")
    assert fractional != source
    incorrect = author("f80_integer_option_bad", fractional, [
        {"kind": "requires", "predicate": "value == 1.5"}, *rules,
    ])
    failure = client.call("commit_workspace", scope(incorrect), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    counterexample, = [row for row in failure["verification"]["failures"] if row["kind"] == "body-postcondition"]
    assert counterexample["evidence"]["counterexample"]["result"] == {
        "type": "Option<U64>", "variant": "Some", "value": {"type": "U64", "bits": "0x0000000000000001"},
    }, counterexample
