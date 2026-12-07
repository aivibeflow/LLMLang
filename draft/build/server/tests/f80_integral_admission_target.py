"""Build ordinary proof-only conversions through resolved package contracts."""

from fp8_widening_target import declare
from mcp_e2e import apply_request, scope


def integral_u64_source():
    lines = [
        "{",
        "    let exponent = f80::sign_exponent(value) & 0x7fffu16;",
        "    if exponent == 0u16 { return 0u64; }",
        "    let shift = 0x403eu16 - exponent;",
        "    let significand = f80::significand(value);",
    ]
    value = "significand"
    for step in (32, 16, 8, 4, 2, 1):
        name = f"shifted_{step}"
        lines.append(f"    let {name} = if shift & {step}u16 != 0u16 "
                     f"{{ {value} >> {step} }} else {{ {value} }};")
        value = name
    lines.extend([f"    {value}", "}"])
    return "\n".join(lines)


def check_f80_integral_admission(client):
    version = {"op": "set_version", "version": "1", "expected_version": None}
    rule = {"kind": "requires", "predicate": "fits_u64(value)"}
    provider = declare("proof_integer", "(value: F80) -> U64", integral_u64_source(), [
        rule, {"kind": "ensures", "predicate": "exact(value, result)"},
    ])

    def author(label, operand):
        workspace = client.call("create_package", {"name": label, "language_version": "2.5.8.1.1"})
        operations = [version, *provider, *declare("call_conversion", "() -> U64", f"""{{
    {label}::proof_integer({operand})
}}""", [])]
        return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, label, operations))

    good = author("f80_word_gate", "18446744073709551615.0f80")
    report = client.call("verify_workspace", scope(good))["report"]
    caller = good["identities"]["call_conversion"]
    callee = good["identities"]["proof_integer"]
    required = good["identities"]["proof_integer_contract"]
    assert report["ok"] and any(
        row["implementation_hash"] == caller and row["callee_impl_hash"] == callee
        and row["kind"] == "callee_precondition" and row["contract_hash"] == required
        and row["status"] == "VERIFIED" for row in report["report"]["floating_checks"]
    ), report
    published = client.call("commit_workspace", scope(good))
    built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64"})
    assert "f80_word_gate.call_conversion" in built["exports"], built

    bad = author("f80_word_bad", "18446744073709551616.0f80")
    failure = client.call("commit_workspace", scope(bad), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    assert any(row["kind"] == "callee-precondition"
               and row["function"]["impl_hash"] == bad["identities"]["call_conversion"]
               for row in failure["verification"]["failures"]), failure
