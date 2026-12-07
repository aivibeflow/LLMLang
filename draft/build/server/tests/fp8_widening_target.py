"""Prove and exercise an ordinary LLMLang E5M2 to binary64 conversion."""

import json
import os
import subprocess

from mcp_e2e import DRAFT, apply_request, local, scope
from run_timing import step


SIGNATURE = "(value: F8E5M2) -> F64"
SOURCE = DRAFT / "src/server/upgrade/e5m2_to_f64.llm"
BODY = SOURCE.read_text(encoding="utf-8").strip()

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
    client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    path = DRAFT / "packages/libm"
    provider = client.call("import_package", {"path": str(path)})
    workspace = client.call("open_workspace", {"snapshot_id": provider["snapshot_id"]})
    rules = [{"kind": "ensures", "predicate": POSTCONDITION}]
    implementations = [row["implHash"] for row in json.loads((path / "functions.json").read_text())
                       if row["canonicalBody"] == BODY]
    implementation, = implementations
    report = client.call("verify_workspace", scope(workspace))["report"]
    assert report["ok"], report
    checks = [row for row in report["report"]["floating_checks"]
              if row["implementation_hash"] == implementation
              and row["kind"] in {"body_conformance", "public_refinement"}]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions") for row in checks), checks

    consumer = client.call("create_package", {"name": "fp8_consumer", "language_version": edition})
    authored = client.call("apply_change_set", apply_request(consumer["workspace_id"], 0, "fp8-compare", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "libm", "version": provider["version"], "expected_version": None},
        *declare("verified", SIGNATURE, "{ libm::to_f64_e5m2(value) }", rules),
    ]))
    committed = client.call("commit_workspace", scope(authored))
    for optimize in (False, True):
        built = client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        new = built["exports"]["fp8_consumer.verified"]
        source = root / "fp8_widening.rs"
        source.write_text(f"""use llmlang_native as native;
fn main() {{
    for bits in 0u8..=u8::MAX {{
        let input = native::F8E5M2::from_bits(bits);
        assert_eq!(native::{new}(input).to_bits(), input.to_f64().to_bits(), "{{bits:#04x}}");
    }}
}}
""", encoding="utf-8")
        artifact = root / "fp8-widening"
        with step("compiler", "rustc exhaustive FP8 harness"):
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                            f"llmlang_native={built['artifact']}", "-o", artifact, source], check=True, timeout=30)
        with step("process", "compare all 256 E5M2 encodings"):
            subprocess.run([artifact], check=True, timeout=10)

    invalid = client.call("create_package", {"name": "fp8_invalid", "language_version": edition})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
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

    bounds = client.call("create_package", {"name": "fp8_shift_bounds", "language_version": edition})
    edited = client.call("apply_change_set", apply_request(bounds["workspace_id"], 0, "fp8-shift-bounds", [
        {"op": "set_version", "version": "1", "expected_version": None},
        *declare("word_width_shift", SIGNATURE, BODY.replace("<< 56u32", "<< 64u32"), rules),
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert not report["ok"], report
    assert any("literal shift count must be smaller than the word width" in row.get("diagnostic", "")
               for row in report["report"]["floating_checks"]), report
