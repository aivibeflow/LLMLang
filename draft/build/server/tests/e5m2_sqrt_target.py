"""Prove E5M2 square root against correctly rounded rational midpoint squares."""

from fractions import Fraction
from itertools import groupby
import os
import subprocess

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope
from run_timing import step


def finite_value(encoding):
    exponent, fraction = divmod(encoding, 4)
    significand = fraction if exponent == 0 else fraction + 4
    return significand * Fraction(2) ** ((exponent or 1) - 17)


def oracle():
    finite = [finite_value(encoding) for encoding in range(0x7c)]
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
    expected = [0x7e] * 256
    for encoding, value in enumerate(finite):
        expected[encoding] = round_root(value)
    expected[0x80] = 0x80
    expected[0x7c] = 0x7c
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


def check_e5m2_sqrt(client, root):
    workspace = client.call("create_package", {"name": "e5m2_sqrt", "language_version": "2.5.8.1.1"})
    expected = oracle()
    rules = [{"kind": "ensures", "predicate": oracle_predicate(expected)}]
    signature = "(value: F8E5M2) -> F8E5M2"
    body = (DRAFT / "src/server/upgrade/e5m2_sqrt.llm").read_text(encoding="utf-8").strip()
    version = {"op": "set_version", "version": "1", "expected_version": None}
    rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "e5m2-sqrt-retired", [
        version, *declare("sqrt", signature, "{ builtin__sqrt_e5m2(value) }", rules),
    ]), succeeds=False)
    assert "Use libm::sqrt_e5m2" in rejected["message"], rejected
    authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "e5m2-sqrt", [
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
    committed = client.call("commit_workspace", scope(authored))
    for optimize in (False, True):
        built = client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        sqrt = built["exports"]["e5m2_sqrt.sqrt"]
        source = root / "e5m2-sqrt.rs"
        source.write_text(f"""use llmlang_native as native;
const EXPECTED: [u8; 256] = {expected};
fn main() {{
    for bits in 0u8..=u8::MAX {{
        let input = native::F8E5M2::from_bits(bits);
        let expected = EXPECTED[usize::from(bits)];
        assert_eq!(native::{sqrt}(input).to_bits(), expected, "source {{bits:#04x}}");
        assert_eq!(input.sqrt().to_bits(), expected, "legacy {{bits:#04x}}");
    }}
}}
""", encoding="utf-8")
        artifact = root / "e5m2-sqrt"
        with step("compiler", "rustc exhaustive E5M2 square root harness"):
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                            f"llmlang_native={built['artifact']}", "-o", artifact, source], check=True, timeout=30)
        with step("process", "compare all 256 E5M2 square roots"):
            subprocess.run([artifact], check=True, timeout=10)

    invalid = client.call("create_package", {"name": "e5m2_sqrt_invalid", "language_version": "2.5.8.1.1"})
    cases = (
        ("wrong_zero_sign", "        source\n", "        0u8\n", 0x80),
        ("wrong_subnormal", "{ 0x1cu8 }", "{ 0x1du8 }", 0x01),
        ("wrong_nan_payload", "        0x7eu8\n", "        0x7fu8\n", 0xfc),
        ("wrong_normal", "if half & 2u8 != 0u8", "if half & 1u8 != 0u8", 0x04),
    )
    operations = [version]
    for name, old, new, encoding in cases:
        assert body.count(old) == 1, old
        operations.extend(declare(name, signature, body.replace(old, new),
                                  [{"kind": "requires", "predicate": f"bits(value) == {encoding:#04x}"}, *rules]))
    edited = client.call("apply_change_set", apply_request(
        invalid["workspace_id"], 0, "e5m2-sqrt-negative-controls", operations,
    ))
    rejection = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejection["code"] == "VerificationFailed", rejection
    failed = {row["function"]["impl_hash"] for row in rejection["verification"]["failures"]
              if row["kind"] == "body-postcondition"}
    assert failed == {edited["identities"][case[0]] for case in cases}, rejection
