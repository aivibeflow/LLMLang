"""Verify direct F80 narrowing and reject incorrectly rounded implementations."""

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, local, scope


FORMATS = (
    ("f64", "F64", 52),
    ("f32", "F32", 23),
    ("f16", "F16", 10),
    ("e4m3fn", "F8E4M3FN", 3),
    ("e5m2", "F8E5M2", 2),
)
SOURCE = DRAFT / "src/server/upgrade"


def check_f80_narrowing(client):
    def author(package, mutate):
        workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
        operations = [{"op": "set_version", "version": "1", "expected_version": None}]
        for suffix, kind, fraction_bits in FORMATS:
            body = (SOURCE / f"f80_to_{suffix}.llm").read_text(encoding="utf-8").strip()
            rules = [{"kind": "ensures", "predicate": "rounds_to(value, result)"}]
            if mutate:
                old = "remainder > half || (remainder == half && high & 1u64 != 0u64)"
                assert body.count(old) == 1, body
                body = body.replace(old, "remainder > half")
                halfway = (1 << 63) | (3 << (62 - fraction_bits))
                rules.append({"kind": "requires", "predicate":
                              f"sign_exponent(value) == 0x3fff and significand(value) == {halfway:#x}"})
            operations.extend(declare(f"to_{suffix}", f"(value: F80) -> {kind}", body, rules))
        if mutate:
            body = (SOURCE / "f80_to_f64.llm").read_text(encoding="utf-8").strip()
            shift_guard = "if shift == 64u32"
            assert body.count(shift_guard) == 1, body
            body = body.replace(shift_guard, "if shift == 65u32")
            halfway_to_subnormal = 16383 - 1075
            operations.extend(declare("unguarded_shift", "(value: F80) -> F64", body, [
                {"kind": "requires", "predicate": f"sign_exponent(value) == {halfway_to_subnormal:#x}"},
                {"kind": "ensures", "predicate": "rounds_to(value, result)"},
            ]))
        return client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, package, operations,
        ))

    authored = author("f80_narrowing", False)
    report = client.call("verify_workspace", scope(authored))["report"]
    assert report["ok"], report
    checked = {(row["implementation_hash"], row["kind"])
               for row in report["report"]["floating_checks"]
               if row["status"] == "VERIFIED" and not row.get("primitive_assumptions")}
    assert {(authored["identities"][f"to_{suffix}"], check) for suffix, *_ in FORMATS
            for check in ("body_conformance", "public_refinement")} <= checked, report
    assert client.call("commit_workspace", scope(authored))["snapshot_id"]

    mutated = author("f80_narrowing_mutated", True)
    refused = client.call("commit_workspace", scope(mutated), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    observed = {row["function"]["impl_hash"] for row in refused["verification"]["failures"]
                if row["kind"] == "body-postcondition"}
    expected = {mutated["identities"][f"to_{suffix}"] for suffix, *_ in FORMATS}
    assert observed == expected, (observed, expected)
    assert any(row["function"]["impl_hash"] == mutated["identities"]["unguarded_shift"]
               and row["kind"] == "word-definedness" for row in refused["verification"]["failures"]), refused

def check_retired_f80_narrowing(client):
    workspace = client.call("create_package", {"name": "builtin", "language_version": "2.5.8.1.1"})
    workspace_id = workspace["workspace_id"]
    for suffix, kind, _ in FORMATS:
        name = f"to_{suffix}_f80"
        result = client.call("apply_change_set", apply_request(workspace_id, 0, name, [
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "retired", "signature": f"(value: F80) -> {kind}",
             "canonical_body": f"{{ builtin__{name}(value) }}", "provided_contract": local("plain")},
        ]), succeeds=False)
        assert result["code"] == "ValidationFailed", result
        assert result["message"] == f"builtin__{name} has been retired. Use libm::{name}", result
    assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == 0
