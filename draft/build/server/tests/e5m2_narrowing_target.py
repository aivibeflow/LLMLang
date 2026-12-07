"""Prove binary64 to E5M2 rounding over every dyadic midpoint interval."""

from fractions import Fraction
import struct

from e5m2_sqrt_target import finite_value
from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope


SOURCE_SIGN = 0x8000000000000000
SOURCE_INFINITY = 0x7ff0000000000000
TARGET_SIGN = 0x80
TARGET_INFINITY = 0x7c
TARGET_NAN = 0x7e
SOURCE = DRAFT / "src/server/upgrade/e5m2_from_f64.llm"


def exact_bits(value):
    binary64 = float(value)
    assert Fraction.from_float(binary64) == value, value
    return int.from_bytes(struct.pack(">d", binary64), "big")


def midpoint_bits():
    finite = [finite_value(encoding, 2, 15) for encoding in range(TARGET_INFINITY)]
    # Extend the finite grid by one value to define the nearest-even overflow threshold.
    finite.append(Fraction(65536))
    midpoints = tuple(exact_bits((lower + upper) / 2) for lower, upper in zip(finite, finite[1:]))
    assert midpoints[0] == exact_bits(Fraction(1, 1 << 17))
    assert midpoints[-1] == exact_bits(Fraction(61440))
    return midpoints


def oracle_predicate(midpoints):
    magnitude = f"(bits(value) & {SOURCE_SIGN - 1:#x})"
    result = f"(bits(result) & {TARGET_SIGN - 1:#x})"
    same_sign = (
        f"((bits(value) < {SOURCE_SIGN:#x} and bits(result) < {TARGET_SIGN:#x})"
        f" or (bits(value) >= {SOURCE_SIGN:#x} and bits(result) >= {TARGET_SIGN:#x}))"
    )
    cases = []
    lower = 0
    for output, boundary in enumerate((*midpoints, SOURCE_INFINITY)):
        upper = boundary - (output & 1)
        cases.append(f"({magnitude} >= {lower:#x} and {magnitude} <= {upper:#x} and {result} == {output:#x})")
        lower = upper + 1
    return (
        f"({same_sign} and ({' or '.join(cases)}))"
        f" or ({magnitude} > {SOURCE_INFINITY:#x} and bits(result) == {TARGET_NAN:#x})"
    )


def check_e5m2_narrowing(client):
    midpoints = midpoint_bits()
    rules = [{"kind": "ensures", "predicate": oracle_predicate(midpoints)}]
    signature = "(value: F64) -> F8E5M2"
    body = SOURCE.read_text(encoding="utf-8").strip()
    version = {"op": "set_version", "version": "1", "expected_version": None}
    workspace = client.call("create_package", {"name": "e5m2_narrowing", "language_version": "2.5.8.1.1"})
    rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "e5m2-narrowing-retired", [
        version, *declare("narrow", signature, "{ builtin__from_f64_e5m2(value) }", rules),
    ]), succeeds=False)
    assert "Use libm::from_f64_e5m2" in rejected["message"], rejected
    authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "e5m2-narrowing", [
        version, *declare("narrow", signature, body, rules),
    ]))
    report = client.call("verify_workspace", scope(authored))["report"]
    assert report["ok"], report
    implementation = authored["identities"]["narrow"]
    checks = [
        row for row in report["report"]["floating_checks"]
        if row["implementation_hash"] == implementation
        and row["kind"] in {"body_conformance", "public_refinement"}
    ]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions") for row in checks), checks
    client.call("commit_workspace", scope(authored))

    invalid = client.call("create_package", {"name": "e5m2_narrowing_invalid", "language_version": "2.5.8.1.1"})
    cases = (
        ("wrong_nan", "        0x7eu8\n", "        0xfeu8\n", SOURCE_SIGN | SOURCE_INFINITY | 1),
        ("wrong_zero_sign", "else { 0x80u8 };", "else { 0u8 };", SOURCE_SIGN),
        ("wrong_underflow_tie", "absolute <= 0x3ee0", "absolute < 0x3ee0", midpoints[0]),
        ("wrong_fraction_tie", "fraction < 0x0006", "fraction <= 0x0006", exact_bits(Fraction(11, 8))),
        ("wrong_exponent_tie", "fraction < 0x000e", "fraction <= 0x000e", exact_bits(Fraction(15, 8))),
        ("wrong_overflow_tie", "        0x7cu8\n", "        0x7bu8\n", midpoints[-1]),
    )
    operations = [version]
    for name, old, new, encoding in cases:
        assert body.count(old) == 1, old
        operations.extend(declare(name, signature, body.replace(old, new),
                                  [{"kind": "requires", "predicate": f"bits(value) == {encoding:#x}"}, *rules]))
    edited = client.call("apply_change_set", apply_request(
        invalid["workspace_id"], 0, "e5m2-narrowing-negative-controls", operations,
    ))
    rejection = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejection["code"] == "VerificationFailed", rejection
    failed = {row["function"]["impl_hash"] for row in rejection["verification"]["failures"]
              if row["kind"] == "body-postcondition"}
    expected_failures = {edited["identities"][name]: name for name, *_ in cases}
    assert failed == set(expected_failures), (failed, expected_failures)
