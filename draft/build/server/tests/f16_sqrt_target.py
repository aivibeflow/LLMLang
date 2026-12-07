"""Prove the source half-precision square root and refuse incorrect providers."""

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope


def check_f16_sqrt(client):
    edition = "2.5.8.1.1"
    workspace = client.call("create_package", {"name": "f16_sqrt", "language_version": edition})
    signature = "(value: F16) -> F16"
    body = (DRAFT / "src/server/upgrade/f16_sqrt.llm").read_text(encoding="utf-8").strip()
    rules = [{"kind": "ensures", "predicate": "bits(result) == bits(sqrt(value))"}]
    version = {"op": "set_version", "version": "1", "expected_version": None}
    retired = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, "f16-sqrt-retired", [
            version, *declare("sqrt", signature, "{ builtin__sqrt_f16(value) }", rules),
        ],
    ), succeeds=False)
    assert "Use libm::sqrt_f16" in retired["message"], retired
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "f16-sqrt", [
        version, *declare("sqrt", signature, body, rules),
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert report["ok"], report
    implementation = edited["identities"]["sqrt"]
    checks = [
        row for row in report["report"]["floating_checks"]
        if row["implementation_hash"] == implementation
    ]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions") for row in checks), checks
    client.call("commit_workspace", scope(edited))

    invalid = client.call("create_package", {"name": "f16_sqrt_invalid", "language_version": edition})
    incorrect_rounding = body.replace("remainder_11 > root_11", "remainder_11 >= root_11")
    assert incorrect_rounding != body
    incorrect_zero = body.replace("return value;", "return bitcast::<U16, F16>(0u16);")
    assert incorrect_zero != body
    edited = client.call("apply_change_set", apply_request(invalid["workspace_id"], 0, "f16-sqrt-negative", [
        version,
        *declare("bump_midpoint", signature, incorrect_rounding,
                 [{"kind": "requires", "predicate": "bits(value) == 0x2bff"}, *rules]),
        *declare("erase_zero_sign", signature, incorrect_zero,
                 [{"kind": "requires", "predicate": "bits(value) == 0x8000"}, *rules]),
        *declare("overflow_word", signature, """{
    let source = bitcast::<F16, U16>(value);
    if source == 0u16 {
        let below_zero = source - 1u16;
        return bitcast::<U16, F16>(below_zero);
    }
    bitcast::<U16, F16>(source - 1u16)
}""", [{"kind": "ensures", "predicate": True}]),
    ]))
    rejected = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failed = {(row["function"]["impl_hash"], row["kind"]): row for row in rejected["verification"]["failures"]}
    expected = (
        ("bump_midpoint", "body-postcondition", "0x2bff"),
        ("erase_zero_sign", "body-postcondition", "0x8000"),
        ("overflow_word", "word-definedness", "0x0000"),
    )
    assert set(failed) == {(edited["identities"][name], kind) for name, kind, _ in expected}, rejected
    for name, kind, encoding in expected:
        witness = failed[(edited["identities"][name], kind)]["evidence"]["counterexample"]["value"]
        assert witness == {"type": "F16", "bits": encoding}, witness
