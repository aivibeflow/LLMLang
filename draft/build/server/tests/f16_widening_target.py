"""Prove a source F16 widening and compare every encoding with the current decoder."""

import os
import subprocess

from fp8_widening_target import declare, read_body
from mcp_e2e import apply_request, scope
from run_timing import step


F16_POSTCONDITION = (
    "(is_finite(value) and exact(value, result))"
    " or (bits(value) == 0x7c00 and bits(result) == 0x7ff0000000000000)"
    " or (bits(value) == 0xfc00 and bits(result) == 0xfff0000000000000)"
    " or (bits(value) > 0x7c00 and bits(value) < 0x8000 and bits(result) == 0x7ff8000000000000)"
    " or (bits(value) > 0xfc00 and bits(result) == 0xfff8000000000000)"
)


def check_f16_widening(client, root):
    workspace = client.call("create_package", {"name": "f16_widening", "language_version": "2.5.8.1.1"})
    rules = [{"kind": "ensures", "predicate": F16_POSTCONDITION}]
    signature = "(value: F16) -> F64"
    body = read_body("f16")
    version = {"op": "set_version", "version": "1", "expected_version": None}
    rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "F16-retired", [
        version, *declare("widen", signature, "{ builtin__to_f64_f16(value) }", rules),
    ]), succeeds=False)
    assert "Use libm::to_f64_f16" in rejected["message"], rejected
    authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "F16-widening", [
        version, *declare("widen", signature, body, rules),
    ]))
    report = client.call("verify_workspace", scope(authored))["report"]
    assert report["ok"], report
    implementation = authored["identities"]["widen"]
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
        widen = built["exports"]["f16_widening.widen"]
        source = root / "f16-widening.rs"
        source.write_text(f"""use llmlang_native as native;
fn main() {{
    for bits in 0u16..=u16::MAX {{
        let input = native::F16::from_bits(bits);
        assert_eq!(native::{widen}(input).to_bits(), input.to_f64().to_bits(), "{{bits:#06x}}");
    }}
}}
""", encoding="utf-8")
        artifact = root / "f16-widening"
        with step("compiler", "rustc exhaustive F16 harness"):
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                            f"llmlang_native={built['artifact']}", "-o", artifact, source], check=True, timeout=30)
        with step("process", "compare all 65536 F16 encodings"):
            subprocess.run([artifact], check=True, timeout=10)

    invalid = client.call("create_package", {"name": "f16_widening_invalid", "language_version": "2.5.8.1.1"})
    cases = (
        ("wrong_zero_sign", "0x8000u16", "0x4000u16", "bits(value) == 0x8000"),
        ("wrong_subnormal", "0x3e70_0000_0000_0000u64", "0x3e80_0000_0000_0000u64", "bits(value) == 1"),
        ("wrong_nan_payload", "0x7ff8_0000_0000_0000u64", "0x7ff8_0000_0000_0001u64", "bits(value) == 0x7c01"),
        ("wrong_normal", "<< 42u32", "<< 41u32", "bits(value) == 0x3c01"),
    )
    operations = [version]
    for name, old, new, requires in cases:
        assert body.count(old) == 1, old
        operations.extend(declare(name, signature, body.replace(old, new),
                                  [{"kind": "requires", "predicate": requires}, *rules]))
    edited = client.call("apply_change_set", apply_request(
        invalid["workspace_id"], 0, "F16-widening-negative-controls", operations,
    ))
    rejection = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejection["code"] == "VerificationFailed", rejection
    failed = {row["function"]["impl_hash"] for row in rejection["verification"]["failures"]
              if row["kind"] == "body-postcondition"}
    assert failed == {edited["identities"][case[0]] for case in cases}, rejection
