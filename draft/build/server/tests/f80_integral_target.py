"""Prove all four integral rounding modes and reject faulty publication."""

from f80_integral_package import MODES, declarations, rounding_body, rounding_rules
from fp8_widening_target import declare
from mcp_e2e import apply_request, scope


def check_f80_integral(client):
    package = "f80_integral"
    version = {"op": "set_version", "version": "1", "expected_version": None}
    workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "checked-rounding", [
        version, *declarations(package),
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert report["ok"], report
    checks = report["report"]["floating_checks"]
    for mode in MODES:
        implementation = edited["identities"][mode]
        exact = [row for row in checks if row["implementation_hash"] == implementation]
        assert {"body_conformance", "public_refinement"} <= {row["kind"] for row in exact}, exact
        assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions") for row in exact), exact
    client.call("commit_workspace", scope(edited))

    faults = (
        ("wrong-tie", "round_ties_even", "whole & unit != 0u64", "whole & unit == 0u64", "body-postcondition"),
        ("lost-zero-sign", "trunc", "f80::from_words(sign, 0u64)", "f80::from_words(0u16, 0u64)", "body-postcondition"),
        ("lost-nan-payload", "floor", "if exponent == 0x7fffu16 { return value; }",
         """if exponent == 0x7fffu16 {
        if significand & 0x7fffffffffffffffu64 != 0u64 {
            return f80::from_words(head, 0xc000000000000000u64);
        }
        return value;
    }""",
         "body-postcondition"),
        ("unsafe-shift", "ceil", "(0x403eu16 - exponent)", "(0x407eu16 - exponent)", "word-definedness"),
    )
    for fault, mode, old, new, reason in faults:
        workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
        original = rounding_body(mode)
        assert original.count(old) == 1, (fault, old)
        mutated = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, fault, [
            {**version, "version": fault},
            *declare("mutant", "(value: F80) -> F80", original.replace(old, new), rounding_rules(mode)),
        ]))
        rejected = client.call("commit_workspace", scope(mutated), succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        checks = rejected["verification"]["report"]["report"]["floating_checks"]
        assert any(row["implementation_hash"] == mutated["identities"]["mutant"]
                   and row["kind"] == "body_conformance" and row.get("failed") == reason
                   and row.get("counterexample") for row in checks), (fault, checks)
