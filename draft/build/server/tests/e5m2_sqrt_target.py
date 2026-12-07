"""Prove FP8 square roots against correctly rounded rational midpoint squares."""

from fractions import Fraction
from itertools import groupby

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope


def finite_value(encoding, fraction_bits, bias):
    implicit = 1 << fraction_bits
    exponent, fraction = divmod(encoding, implicit)
    significand = fraction if exponent == 0 else fraction + implicit
    return significand * Fraction(2) ** ((exponent or 1) - bias - fraction_bits)


def rounded_encodings(finite):
    midpoint_squares = [((a + b) / 2) ** 2 for a, b in zip(finite, finite[1:])]

    def round_root(value):
        for lower, midpoint_square in enumerate(midpoint_squares):
            if value < midpoint_square:
                return lower
            if value == midpoint_square:
                return lower + (lower & 1)
        raise AssertionError(f"Square root outside finite range: {value}")

    # Check both tie directions with exact synthetic halfway roots.
    assert round_root(midpoint_squares[0x20]) == 0x20
    assert round_root(midpoint_squares[0x21]) == 0x22
    return [round_root(value) for value in finite]


def oracle():
    expected = [0x7e] * 256
    expected[:0x7c] = rounded_encodings([finite_value(encoding, 2, 15) for encoding in range(0x7c)])
    expected[0x80] = 0x80
    expected[0x7c] = 0x7c
    return expected


def e4m3fn_oracle():
    expected = [0x7f] * 256
    expected[:0x7f] = rounded_encodings([finite_value(encoding, 3, 7) for encoding in range(0x7f)])
    expected[0x80] = 0x80
    return expected


def oracle_predicate(expected):
    cases = []
    for output, group in groupby(enumerate(expected), key=lambda row: row[1]):
        inputs = [encoding for encoding, _ in group]
        if len(inputs) == 1:
            predicate = f"bits(value) == {inputs[0]:#04x}"
        else:
            predicate = f"bits(value) >= {inputs[0]:#04x} and bits(value) <= {inputs[-1]:#04x}"
        cases.append(f"({predicate} and bits(result) == {output:#04x})")
    return " or ".join(cases)


def check_e5m2_sqrt(client):
    cases = (
        ("wrong_zero_sign", "        source\n", "        0u8\n", 0x80),
        ("wrong_subnormal", "{ 0x1cu8 }", "{ 0x1du8 }", 0x01),
        ("wrong_nan_payload", "        0x7eu8\n", "        0x7fu8\n", 0xfc),
        ("wrong_normal", "if half & 2u8 != 0u8", "if half & 1u8 != 0u8", 0x04),
    )
    _check_sqrt(client, "e5m2", "F8E5M2", oracle(), cases)


def check_e4m3fn_sqrt(client):
    cases = (
        ("wrong_zero_sign", "        source\n", "        0u8\n", 0x80),
        ("wrong_subnormal", "{ 0x13u8 }", "{ 0x12u8 }", 0x01),
        ("wrong_nan_sign", "        0x7fu8\n", "        0xffu8\n", 0xff),
        ("wrong_negative", "source >= 0x7fu8", "source >= 0x82u8", 0x81),
        ("wrong_normal", "else if fraction == 0u8 { 3u8 }", "else if fraction == 0u8 { 4u8 }", 0x10),
    )
    _check_sqrt(client, "e4m3fn", "F8E4M3FN", e4m3fn_oracle(), cases)


def _check_sqrt(client, suffix, kind, expected, cases):
    package_name = f"{suffix}_sqrt"
    edition = "2.5.8.1.1"
    workspace = client.call("create_package", {"name": package_name, "language_version": edition})
    rules = [{"kind": "ensures", "predicate": oracle_predicate(expected)}]
    signature = f"(value: {kind}) -> {kind}"
    body = (DRAFT / "src/server/upgrade" / f"{suffix}_sqrt.llm").read_text(encoding="utf-8").strip()
    version = {"op": "set_version", "version": "1", "expected_version": None}
    rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, f"{suffix}-sqrt-retired", [
        version, *declare("sqrt", signature, f"{{ builtin__sqrt_{suffix}(value) }}", rules),
    ]), succeeds=False)
    assert f"Use libm::sqrt_{suffix}" in rejected["message"], rejected
    authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, f"{suffix}-sqrt", [
        version, *declare("sqrt", signature, body, rules),
    ]))
    report = client.call("verify_workspace", scope(authored))["report"]
    assert report["ok"], report
    implementation = authored["identities"]["sqrt"]
    checks = [
        row for row in report["report"]["floating_checks"]
        if row["implementation_hash"] == implementation
        and row["kind"] in {"body_conformance", "public_refinement"}
    ]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions") for row in checks), checks
    client.call("commit_workspace", scope(authored))

    invalid = client.call("create_package", {"name": f"{package_name}_invalid", "language_version": edition})
    operations = [version]
    for name, old, new, encoding in cases:
        assert body.count(old) == 1, old
        operations.extend(declare(name, signature, body.replace(old, new),
                                  [{"kind": "requires", "predicate": f"bits(value) == {encoding:#04x}"}, *rules]))
    edited = client.call("apply_change_set", apply_request(
        invalid["workspace_id"], 0, f"{suffix}-sqrt-negative-controls", operations,
    ))
    rejection = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejection["code"] == "VerificationFailed", rejection
    failed = {row["function"]["impl_hash"] for row in rejection["verification"]["failures"]
              if row["kind"] == "body-postcondition"}
    assert failed == {edited["identities"][case[0]] for case in cases}, rejection
