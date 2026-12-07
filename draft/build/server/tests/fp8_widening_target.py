"""Prove FP8 widenings and compare their output bits with the native decoder."""

import json
import os
import subprocess

from mcp_e2e import DRAFT, apply_request, local, scope
from run_timing import step


E5M2_POSTCONDITION = (
    "(is_finite(value) and exact(value, result))"
    " or (bits(value) == 0x7c and bits(result) == 0x7ff0000000000000)"
    " or (bits(value) == 0xfc and bits(result) == 0xfff0000000000000)"
    " or (bits(value) > 0x7c and bits(value) < 0x80 and bits(result) == 0x7ff8000000000000)"
    " or (bits(value) > 0xfc and bits(result) == 0xfff8000000000000)"
)
E4M3FN_POSTCONDITION = (
    "(is_finite(value) and exact(value, result))"
    " or (bits(value) == 0x7f and bits(result) == 0x7ff8000000000000)"
    " or (bits(value) == 0xff and bits(result) == 0xfff8000000000000)"
)


def read_body(suffix):
    source = DRAFT / "src/server/upgrade" / f"{suffix}_to_f64.llm"
    return source.read_text(encoding="utf-8").strip()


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
    client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    path = DRAFT / "packages/libm"
    provider = client.call("import_package", {"path": str(path)})
    workspace = client.call("open_workspace", {"snapshot_id": provider["snapshot_id"]})
    report = client.call("verify_workspace", scope(workspace))["report"]
    assert report["ok"], report
    functions = json.loads((path / "functions.json").read_text())
    _check_widening(client, root, provider, report, functions, "e5m2", "F8E5M2", E5M2_POSTCONDITION, (
        ("wrong_subnormal", "0x3ef0_0000_0000_0000u64", "0x3f00_0000_0000_0000u64", "bits(value) == 1"),
        ("wrong_nan", "0x7ff8_0000_0000_0000u64", "0x7ff0_0000_0000_0000u64", "bits(value) == 0xfd"),
        ("wrong_normal", "<< 50u32", "<< 49u32", "bits(value) == 0x3d"),
    ))
    _check_widening(client, root, provider, report, functions, "e4m3fn", "F8E4M3FN", E4M3FN_POSTCONDITION, (
        ("wrong_subnormal", "0x3f60_0000_0000_0000u64", "0x3f70_0000_0000_0000u64", "bits(value) == 1"),
        ("wrong_nan", "0x7ff8_0000_0000_0000u64", "0x7ff0_0000_0000_0000u64", "bits(value) == 0xff"),
        ("wrong_normal", "<< 49u32", "<< 48u32", "bits(value) == 0x7e"),
    ))


def _check_widening(client, root, provider, report, functions, suffix, kind, postcondition, cases):
    edition = "2.5.8.1.1"
    rules = [{"kind": "ensures", "predicate": postcondition}]
    body = read_body(suffix)
    signature = f"(value: {kind}) -> F64"
    implementation, = (row["implHash"] for row in functions if row["canonicalBody"] == body)
    checks = [row for row in report["report"]["floating_checks"]
              if row["implementation_hash"] == implementation
              and row["kind"] in {"body_conformance", "public_refinement"}]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions") for row in checks), checks

    consumer = client.call("create_package", {"name": f"fp8_{suffix}_consumer", "language_version": edition})
    authored = client.call("apply_change_set", apply_request(consumer["workspace_id"], 0, "fp8-compare", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "libm", "version": provider["version"], "expected_version": None},
        *declare("verified", signature, f"{{ libm::to_f64_{suffix}(value) }}", rules),
    ]))
    committed = client.call("commit_workspace", scope(authored))
    for optimize in (False, True):
        built = client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        new = built["exports"][f"fp8_{suffix}_consumer.verified"]
        source = root / f"{suffix}_widening.rs"
        source.write_text(f"""use llmlang_native as native;
fn main() {{
    for bits in 0u8..=u8::MAX {{
        let input = native::{kind}::from_bits(bits);
        assert_eq!(native::{new}(input).to_bits(), input.to_f64().to_bits(), "{{bits:#04x}}");
    }}
}}
""", encoding="utf-8")
        artifact = root / f"{suffix}-widening"
        with step("compiler", "rustc exhaustive FP8 harness"):
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                            f"llmlang_native={built['artifact']}", "-o", artifact, source], check=True, timeout=30)
        with step("process", f"compare all 256 {suffix} encodings"):
            subprocess.run([artifact], check=True, timeout=10)

    invalid = client.call("create_package", {"name": f"fp8_{suffix}_invalid", "language_version": edition})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    cases = (("wrong_zero_sign", "<< 56u32", "<< 55u32", "bits(value) == 0x80"), *cases)
    for name, old, new, requires in cases:
        assert body.count(old) == 1, old
        operations.extend(declare(name, signature, body.replace(old, new),
                                  [{"kind": "requires", "predicate": requires}, *rules]))
    edited = client.call("apply_change_set", apply_request(
        invalid["workspace_id"], 0, "fp8-negative-controls", operations,
    ))
    rejection = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejection["code"] == "VerificationFailed", rejection
    failed = {row["function"]["impl_hash"] for row in rejection["verification"]["failures"]
              if row["kind"] == "body-postcondition"}
    assert failed == {edited["identities"][case[0]] for case in cases}, rejection

    bounds = client.call("create_package", {"name": f"fp8_{suffix}_shift_bounds", "language_version": edition})
    edited = client.call("apply_change_set", apply_request(bounds["workspace_id"], 0, "fp8-shift-bounds", [
        {"op": "set_version", "version": "1", "expected_version": None},
        *declare("word_width_shift", signature, body.replace("<< 56u32", "<< 64u32"), rules),
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert not report["ok"], report
    assert any("literal shift count must be smaller than the word width" in row.get("diagnostic", "")
               for row in report["report"]["floating_checks"]), report
