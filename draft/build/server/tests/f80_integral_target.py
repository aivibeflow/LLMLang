"""Prove all four integral rounding modes and reject faulty publication."""

import json

from f80_integral_package import MODES, declarations, rounding_body, rounding_rules
from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope


def check_published_f80_integral_aliases():
    package = DRAFT / "packages/libm"
    interfaces = {row["name"]: row for row in json.loads((package / "interfaces.json").read_text())}
    bindings = json.loads((package / "bindings.json").read_text())
    functions = {row["implHash"]: row for row in json.loads((package / "functions.json").read_text())}
    for mode, (_, alias) in MODES.items():
        canonical = interfaces[f"libm.{mode}_f80"]
        alternate = interfaces[f"libm.{alias}"]
        assert canonical["publicContractHash"] == alternate["publicContractHash"]
        selected = [next(row["implHash"] for row in bindings if row["interfaceHash"] == interface["interfaceHash"])
                    for interface in (canonical, alternate)]
        assert selected[0] == selected[1], (mode, selected)
        function = functions[selected[0]]
        assert function["providedContractHash"] == canonical["publicContractHash"], function
        assert function["canonicalBody"] == rounding_body(mode), function


def check_f80_integral(client):
    package = "f80_integral"
    version = {"op": "set_version", "version": "1", "expected_version": None}
    workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "checked-rounding", [
        version, *declarations(package),
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]
    if report["report"]["status"] == "UNKNOWN":
        unresolved = [row for row in report["report"]["floating_checks"] if row["status"] != "VERIFIED"]
        assert unresolved and all(row["status"] == "UNKNOWN" and row.get("diagnostic") == "verification time limit"
                                  for row in unresolved), report
        # The unchanged request can reuse the completed proof receipts.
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
        failures = [row for row in checks if row["implementation_hash"] == mutated["identities"]["mutant"]
                    and row["kind"] == "body_conformance" and row.get("failed") == reason]
        assert len(failures) == 1, (fault, checks)
        check_counterexample(fault, failures[0]["counterexample"])


def check_counterexample(fault, witness):
    value = int(witness["value"]["bits"], 16)
    head, significand = value >> 64, value & 0xffffffffffffffff
    exponent = head & 0x7fff
    if fault == "unsafe-shift":
        assert 0x3fff <= exponent < 0x403e and 0x407e - exponent >= 64, witness
        return

    result = int(witness["result"]["bits"], 16)
    if fault == "wrong-tie":
        assert 0x3fff <= exponent < 0x403e, witness
        unit = 1 << (0x403e - exponent)
        assert significand & (unit - 1) == unit >> 1, witness
    elif fault == "lost-zero-sign":
        assert head & 0x8000 and exponent < 0x3fff and significand and result == 0, witness
    elif fault == "lost-nan-payload":
        assert exponent == 0x7fff and significand & 0x7fffffffffffffff, witness
        assert result >> 64 == head and result & 0xffffffffffffffff == 0xc000000000000000, witness
        assert result != value, witness
    else:
        raise AssertionError(f"unexpected rounding fixture {fault}")
