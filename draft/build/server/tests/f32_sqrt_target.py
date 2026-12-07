"""Verify the x86-64 F32 provider and check complete public coverage."""

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, local, scope


def case(mask, bits):
    return f"(bits(value) & {mask:#x}) == {bits:#x}"


def positive_finite_cases(fraction, exponent):
    # A finite normal exponent has both bit values. Fix its low bit (effective
    # parity) and the position of its first opposite bit. A subnormal has a
    # zero encoded exponent and one fixed leading fraction bit.
    sign = 1 << (fraction + exponent)
    for low_bit in (0, 1):
        for first_opposite in range(1, exponent):
            exponent_mask = (1 << (first_opposite + 1)) - 1
            exponent_bits = (1 << first_opposite) if low_bit == 0 else (1 << first_opposite) - 1
            yield case(sign | (exponent_mask << fraction), exponent_bits << fraction)
    mask = (sign << 1) - 1
    for leading in range(fraction):
        yield case((mask << leading) & mask, 1 << leading)


def ensure(condition):
    return {"kind": "ensures", "predicate": condition}


def specializes(domain, guarantee):
    return ensure(f"not ({domain}) or ({guarantee})")


def declarations(name, width, body, provided, public_rules):
    public = f"{name}_public"
    ops = declare(name, f"(value: F{width}) -> F{width}", body, provided)
    ops[1]["arch"] = "x86_64"
    ops[2]["public_contract"] = local(public)
    ops[3]["arch"] = "x86_64"
    return [{"op": "put_contract", "id": public, "rules": public_rules}, *ops]


def check_f32_sqrt(client):
    width, fraction, exponent = 32, 23, 8
    sign = 1 << (width - 1)
    infinity = ((1 << exponent) - 1) << fraction
    quiet = 1 << (fraction - 1)
    negative_indefinite = sign | infinity | quiet
    math = "result == sqrt(value)"
    nan_payload = f"bits(result) == (bits(value) | {quiet:#x})"
    invalid_nan = f"bits(result) == {negative_indefinite:#x}"
    same_bits = "bits(result) == bits(value)"
    zero = case(sign - 1, 0)
    positive_infinity = f"bits(value) == {infinity:#x}"
    negative_nonzero_number = (
        f"{case(sign, sign)} and bits(value) != {sign:#x} and not is_nan(value)"
    )
    public_rules = [
        ensure(f"{math} or is_nan(result)"),
        specializes("not is_nan(sqrt(value))", math),
        specializes(zero, same_bits),
        specializes("is_nan(value)", nan_payload),
        specializes(negative_nonzero_number, invalid_nan),
    ]
    finite = list(positive_finite_cases(fraction, exponent))
    special = [
        specializes(zero, same_bits),
        specializes(positive_infinity, same_bits),
        specializes("is_nan(value)", nan_payload),
        specializes(negative_nonzero_number, invalid_nan),
    ]

    edition = "2.5.8.1.1"
    workspace = client.call("create_package", {"name": f"f{width}_sqrt", "language_version": edition})
    version = {"op": "set_version", "version": "1", "expected_version": None}
    body = (DRAFT / f"src/server/upgrade/f{width}_sqrt.llm").read_text(encoding="utf-8").strip()
    provided = [specializes(domain, math) for domain in finite] + special
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "prove-root", [
        version, *declarations("sqrt", width, body, provided, public_rules),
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

    invalid = client.call("create_package", {"name": f"f{width}_sqrt_invalid", "language_version": edition})
    wrong = body.replace(f"if bump {{ truncated + 1u{width} }} else {{ truncated }}", "truncated")
    discarded_payload = body.replace(f"source | {quiet:#x}u{width}", f"{infinity | quiet:#x}u{width}")
    assert wrong != body and discarded_payload != body
    rounds_up = 0x3fc00000
    edited = client.call("apply_change_set", apply_request(invalid["workspace_id"], 0, "reject-root", [
        version,
        *declarations("truncate", width, wrong, [specializes(f"bits(value) == {rounds_up:#x}", math)], public_rules),
        *declarations("missing_coverage", width, body, [specializes(finite[0], math)], public_rules),
        *declarations("erase_payload", width, discarded_payload, [special[2]], public_rules),
    ]))
    rejected = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = {(row["function"]["impl_hash"], row["kind"]) for row in rejected["verification"]["failures"]}
    assert (edited["identities"]["truncate"], "body-postcondition") in failures, rejected
    assert (edited["identities"]["missing_coverage"], "provider-guarantee") in failures, rejected
    assert (edited["identities"]["erase_payload"], "body-postcondition") in failures, rejected

