"""Build ordinary proof-only conversions through resolved package contracts."""

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope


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
    client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    libm = client.call("import_package", {"path": str(DRAFT / "packages/libm")})
    version = {"op": "set_version", "version": "1", "expected_version": None}
    pin_libm = {"op": "pin_dependency", "name": "libm", "version": libm["version"],
                "expected_version": None}
    rule = {"kind": "requires", "predicate": "fits_u64(value)"}
    provider = declare("proof_integer", "(value: F80) -> U64", integral_u64_source(), [
        rule, {"kind": "ensures", "predicate": "exact(value, result)"},
    ])

    def author(label, operand, *, succeeds=True):
        workspace = client.call("create_package", {"name": label, "language_version": "2.5.8.1.1"})
        operations = [version, pin_libm, *provider, *declare("call_conversion", "() -> U64", f"""{{
    {label}::proof_integer({operand})
}}""", [])]
        return client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, label, operations,
        ), succeeds=succeeds)

    for label, argument in (
        ("f80_word_missing_truncation", "1.0f80"),
        ("f80_word_wrong_rounding", "libm::floor_f80(1.0f80)"),
        ("f80_word_indirect", "{ let v = libm::trunc_f80(1.0f80); v }"),
    ):
        rejected = author(label, argument, succeeds=False)
        assert "requires an explicit libm::trunc_f80" in rejected["message"], rejected

    good = author("f80_word_gate", "libm::trunc_f80(18446744073709551615.0f80)")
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

    direct = client.call("create_package", {"name": "f80_word_direct", "language_version": "2.5.8.1.1"})
    rejected = client.call("apply_change_set", apply_request(direct["workspace_id"], 0, "missing-trunc", [
        version, {"op": "pin_dependency", "name": "f80_word_gate", "version": published["version"],
                  "expected_version": None},
        *declare("direct_conversion", "() -> U64", f'{{ call("{callee}", "{required}", 1.0f80) }}', []),
    ]), succeeds=False)
    assert "requires an explicit libm::trunc_f80" in rejected["message"], rejected

    bad = author("f80_word_bad", "libm::truncl(-1.0f80)")
    failure = client.call("commit_workspace", scope(bad), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    assert any(row["kind"] == "callee-precondition"
               and row["function"]["impl_hash"] == bad["identities"]["call_conversion"]
               for row in failure["verification"]["failures"]), failure
