"""Publish directly rounded F16 and reject incorrect providers through MCP."""

from mcp_e2e import DRAFT, apply_request, scope
from fp8_widening_target import declare


def check_f16_narrowing(client):
    source = (DRAFT / "src/server/upgrade/f16_from_f64.llm").read_text(encoding="utf-8").strip()
    signature = "(value: F64) -> F16"
    rules = [{"kind": "ensures", "predicate": "rounds_to(value, result)"}]
    version = {"op": "set_version", "version": "1", "expected_version": None}
    workspace = client.call("create_package", {"name": "f16_narrowing", "language_version": "2.5.8.1.1"})
    retired = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, "f16-narrowing-retired", [
            version, *declare("narrow", signature, "{ builtin__from_f64_f16(value) }", rules),
        ],
    ), succeeds=False)
    assert "Use libm::from_f64_f16" in retired["message"], retired
    authored = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, "f16-narrowing", [version, *declare("narrow", signature, source, rules)],
    ))
    report = client.call("verify_workspace", scope(authored))["report"]
    implementation = authored["identities"]["narrow"]
    checks = [
        row for row in report["report"]["floating_checks"]
        if row["implementation_hash"] == implementation
        and row["kind"] in {"body_conformance", "public_refinement"}
    ]
    assert report["ok"] and {row["kind"] for row in checks} == {
        "body_conformance", "public_refinement",
    }, report
    assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions") for row in checks), checks
    client.call("commit_workspace", scope(authored))

    mutations = (
        ("wrong_fraction_tie", " || (remainder == 0x0000020000000000u64 && packed & 1u16 != 0u16)",
         "", 0x3ff0060000000000),
        ("wrong_overflow", "sign | 0x7c00u16", "sign | 0x7bffu16", 0x40effe0000000000),
        ("wrong_nan_sign", "{ 0x7e00u16 }", "{ 0xfe00u16 }", 0xfff0000000000001),
    )
    invalid = client.call("create_package", {"name": "f16_narrowing_invalid", "language_version": "2.5.8.1.1"})
    operations = [version]
    for name, old, new, encoding in mutations:
        assert source.count(old) == 1, old
        # The independent exact input isolate gives a stable, meaningful counterexample.
        precondition = {"kind": "requires", "predicate": f"bits(value) == {encoding:#x}"}
        operations.extend(declare(name, signature, source.replace(old, new), [precondition, *rules]))
    edited = client.call("apply_change_set", apply_request(
        invalid["workspace_id"], 0, "f16-narrowing-negative-controls", operations,
    ))
    rejected = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failed = {row["function"]["impl_hash"]: row for row in rejected["verification"]["failures"]
              if row["kind"] == "body-postcondition"}
    assert set(failed) == {edited["identities"][name] for name, *_ in mutations}, rejected
    for name, _, _, encoding in mutations:
        witness = failed[edited["identities"][name]]["evidence"]["counterexample"]["value"]
        assert witness["type"] == "F64" and int(witness["bits"], 16) == encoding, witness
