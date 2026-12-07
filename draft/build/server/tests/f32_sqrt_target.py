"""Prove the full F32 source implementation and check public coverage."""

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, local, scope


PUBLIC_POSTCONDITION = (
    "(result == sqrt(value) or (is_nan(sqrt(value)) and bits(result) == 0x7fc00000))"
    " and ((bits(value) != 0 and bits(value) != 0x80000000) or bits(result) == bits(value))"
)


def case(mask, bits):
    return f"(bits(value) & {mask:#x}) == {bits:#x}"


def positive_finite_cases():
    # Normal exponent encodings contain both bit values. Fix the low
    # exponent bit (effective parity) and the position of its first opposite
    # bit. Subnormal encodings select the position of their leading bit.
    for low_bit in (0, 1):
        for first_opposite in range(1, 8):
            exponent_mask = (1 << (first_opposite + 1)) - 1
            exponent_bits = (1 << first_opposite) if low_bit == 0 else (1 << first_opposite) - 1
            yield case(0x80000000 | (exponent_mask << 23), exponent_bits << 23)
    for leading in range(23):
        yield case((0xffffffff << leading) & 0xffffffff, 1 << leading)


def ensure(condition):
    return {"kind": "ensures", "predicate": condition}


def specializes(domain):
    return ensure(f"not ({domain}) or ({PUBLIC_POSTCONDITION})")


def declarations(name, body, provided):
    public = f"{name}_public"
    ops = declare(name, "(value: F32) -> F32", body, provided)
    ops[2]["public_contract"] = local(public)
    return [{"op": "put_contract", "id": public, "rules": [ensure(PUBLIC_POSTCONDITION)]}, *ops]


def check_f32_sqrt(client):
    edition = "2.5.8.1.1"
    workspace = client.call("create_package", {"name": "f32_sqrt", "language_version": edition})
    version = {"op": "set_version", "version": "1", "expected_version": None}
    body = (DRAFT / "src/server/upgrade/f32_sqrt.llm").read_text(encoding="utf-8").strip()
    finite = list(positive_finite_cases())
    special = [
        case(0x7fffffff, 0),        # Either zero.
        case(0xffffffff, 0x7f800000),
        "bits(value) > 0x7f800000 and bits(value) != 0x80000000",  # NaNs and negative nonzero values.
    ]
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "prove-f32-root", [
        version, *declarations("sqrt", body, [specializes(domain) for domain in [*finite, *special]]),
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

    invalid = client.call("create_package", {"name": "f32_sqrt_invalid", "language_version": edition})
    wrong = body.replace("if bump { truncated + 1u32 } else { truncated }", "truncated")
    assert wrong != body
    edited = client.call("apply_change_set", apply_request(invalid["workspace_id"], 0, "reject-f32-root", [
        version,
        *declarations("truncate", wrong, [specializes(finite[0])]),
        *declarations("missing_coverage", body, [specializes(finite[0])]),
    ]))
    rejected = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = {(row["function"]["impl_hash"], row["kind"]) for row in rejected["verification"]["failures"]}
    assert (edited["identities"]["truncate"], "body-postcondition") in failures, rejected
    assert (edited["identities"]["missing_coverage"], "provider-guarantee") in failures, rejected
