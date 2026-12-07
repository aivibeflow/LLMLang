"""Prove and exercise an ordinary LLMLang E5M2 to binary64 conversion."""

import os
import subprocess

from mcp_e2e import DRAFT, apply_request, local, scope
from run_timing import step


SIGNATURE = "(value: F8E5M2) -> F64"
# Adding the binary64 bias difference (1008) to the E5M2 exponent
# gives 0x3f0 + exponent below 16 and 0x400 + (exponent - 16) otherwise.
BODY = """{
    let source = bitcast::<F8E5M2, U8>(value);
    let exponent = source & 0x7cu8;
    let fraction = source & 3u8;
    let sign = ((source & 0x80u8) as U64) << 56u32;
    let magnitude = if exponent == 0u8 {
        if fraction == 0u8 {
            0u64
        } else if fraction == 1u8 {
            0x3ef0_0000_0000_0000u64
        } else if fraction == 2u8 {
            0x3f00_0000_0000_0000u64
        } else {
            0x3f08_0000_0000_0000u64
        }
    } else if exponent == 0x7cu8 {
        if fraction == 0u8 { 0x7ff0_0000_0000_0000u64 } else { 0x7ff8_0000_0000_0000u64 }
    } else {
        let base = if exponent < 0x40u8 { 0x3f00_0000_0000_0000u64 } else { 0x4000_0000_0000_0000u64 };
        base | (((source & 0x3fu8) as U64) << 50u32)
    };
    bitcast::<U64, F64>(sign | magnitude)
}"""

POSTCONDITION = (
    "(is_finite(value) and exact(value, result))"
    " or (bits(value) == 0x7c and bits(result) == 0x7ff0000000000000)"
    " or (bits(value) == 0xfc and bits(result) == 0xfff0000000000000)"
    " or (bits(value) > 0x7c and bits(value) < 0x80 and bits(result) == 0x7ff8000000000000)"
    " or (bits(value) > 0xfc and bits(result) == 0xfff8000000000000)"
)


def declare(name, signature, body, rules):
    return [
        {"op": "put_contract", "id": f"{name}_contract", "rules": rules},
        {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
         "provided_contract": local(f"{name}_contract")},
        {"op": "put_interface", "id": f"{name}_api", "name": name,
         "public_contract": local(f"{name}_contract")},
        {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
         "expected_implementation": None},
    ]


def check_fp8_widening(client, root):
    edition = "2.5.8.1.1"
    builtin = client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    workspace = client.call("create_package", {"name": "libm", "language_version": edition})
    rules = [{"kind": "ensures", "predicate": POSTCONDITION}]
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "fp8-widening", [
        {"op": "set_version", "version": "test-e5m2-widening", "expected_version": None},
        *declare("to_f64_e5m2", SIGNATURE, BODY, rules),
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert report["ok"], report
    checks = report["report"]["floating_checks"]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions") for row in checks), checks
    provider = client.call("commit_workspace", scope(edited))

    consumer = client.call("create_package", {"name": "fp8_consumer", "language_version": edition})
    authored = client.call("apply_change_set", apply_request(consumer["workspace_id"], 0, "fp8-compare", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "libm", "version": provider["version"], "expected_version": None},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        *declare("verified", SIGNATURE, "{ libm::to_f64_e5m2(value) }", rules),
        *declare("previous", SIGNATURE, "{ builtin::to_f64_e5m2(value) }", []),
    ]))
    committed = client.call("commit_workspace", scope(authored))
    for optimize in (False, True):
        built = client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        old = built["exports"]["fp8_consumer.previous"]
        new = built["exports"]["fp8_consumer.verified"]
        source = root / "fp8_widening.rs"
        source.write_text(f"""use llmlang_native as native;
fn main() {{
    for bits in 0u8..=u8::MAX {{
        let input = native::F8E5M2::from_bits(bits);
        assert_eq!(native::{new}(input).to_bits(), native::{old}(input).to_bits(), "{{bits:#04x}}");
    }}
}}
""", encoding="utf-8")
        artifact = root / "fp8-widening"
        with step("compiler", "rustc exhaustive FP8 harness"):
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                            f"llmlang_native={built['artifact']}", "-o", artifact, source], check=True, timeout=30)
        with step("process", "compare all 256 E5M2 encodings"):
            subprocess.run([artifact], check=True, timeout=10)

    invalid = client.call("open_workspace", {"snapshot_id": provider["snapshot_id"]})
    operations = [{"op": "set_version", "version": "test-e5m2-widening-invalid",
                   "expected_version": provider["version"]}]
    cases = (
        ("wrong_zero_sign", "<< 56u32", "<< 55u32", "bits(value) == 0x80"),
        ("wrong_subnormal", "0x3ef0_0000_0000_0000u64", "0x3f00_0000_0000_0000u64", "bits(value) == 1"),
        ("wrong_nan", "0x7ff8_0000_0000_0000u64", "0x7ff0_0000_0000_0000u64", "bits(value) == 0xfd"),
        ("wrong_normal", "<< 50u32", "<< 49u32", "bits(value) == 0x3d"),
    )
    for name, old, new, requires in cases:
        assert BODY.count(old) == 1, old
        operations.extend(declare(name, SIGNATURE, BODY.replace(old, new),
                                  [{"kind": "requires", "predicate": requires}, *rules]))
    edited = client.call("apply_change_set", apply_request(
        invalid["workspace_id"], 0, "fp8-negative-controls", operations,
    ))
    rejection = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejection["code"] == "VerificationFailed", rejection
    failed = {row["function"]["impl_hash"] for row in rejection["verification"]["failures"]
              if row["kind"] == "body-postcondition"}
    assert failed == {edited["identities"][case[0]] for case in cases}, rejection

    bounds = client.call("open_workspace", {"snapshot_id": provider["snapshot_id"]})
    edited = client.call("apply_change_set", apply_request(bounds["workspace_id"], 0, "fp8-shift-bounds", [
        {"op": "set_version", "version": "test-e5m2-widening-overshift", "expected_version": provider["version"]},
        *declare("word_width_shift", SIGNATURE, BODY.replace("<< 56u32", "<< 64u32"), rules),
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert not report["ok"], report
    assert any("literal shift count must be smaller than the word width" in row.get("diagnostic", "")
               for row in report["report"]["floating_checks"]), report
