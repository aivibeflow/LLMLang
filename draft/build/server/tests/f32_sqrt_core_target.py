"""Prove the F32 significand kernel on both normalized exponent parities."""

from fp8_widening_target import declare
from mcp_e2e import apply_request, scope


def core_body(parity, round_to_nearest=True):
    lines = [
        "let bits = bitcast::<F32, U32>(value);",
        "let mantissa = (bits & 0x7fffffu32) | 0x800000u32;",
        "let root_0 = 0x8000000u32;",
        f"let remainder_0 = (mantissa << {4 + parity}u32) - root_0;",
    ]
    for step in range(1, 28):
        previous = step - 1
        digit = f"{1 << (27 - step)}u32"
        lines.extend([
            f"let doubled_{step} = remainder_{previous} << 1u32;",
            f"let trial_{step} = (root_{previous} << 1u32) + {digit};",
            f"let difference_{step} = (doubled_{step} | 0x40000000u32) - trial_{step};",
            f"let hit_{step} = difference_{step} & 0x20000000u32 == 0u32;",
            f"let root_{step} = if hit_{step} {{ root_{previous} | {digit} }} else {{ root_{previous} }};",
            f"let remainder_{step} = (if hit_{step} {{ difference_{step} }} else {{ doubled_{step} }}) & 0x1fffffffu32;",
        ])
    lines.extend([
        "let sticky = if remainder_27 == 0u32 { root_27 & 1u32 } else { 1u32 };",
        "let retained = (root_27 >> 1u32) | sticky;",
        "let truncated = retained >> 3u32;",
    ])
    if round_to_nearest:
        lines.extend([
            "let bump = (retained & 4u32) != 0u32 && ((retained & 3u32) != 0u32 || (truncated & 1u32) != 0u32);",
            "let rounded = if bump { truncated + 1u32 } else { truncated };",
        ])
    else:
        lines.append("let rounded = truncated;")
    lines.append("bitcast::<U32, F32>(0x3f000000u32 + rounded)")
    return "{\n    " + "\n    ".join(lines) + "\n}"


def declarations(name, parity, round_to_nearest=True, positive_root=True):
    positive = "result > 0" if positive_root else "result < 0"
    guard = f"(bits(value) & 0x7f800000) == {(127 + parity) << 23}"
    return declare(name, "(value: F32) -> F32", core_body(parity, round_to_nearest), [
        {"kind": "requires", "predicate": "(bits(value) & 0x80000000) == 0"},
        {"kind": "requires", "predicate": f"(bits(value) & 0x7f800000) == {(127 + parity) << 23}"},
        {"kind": "ensures", "predicate": f"not ({guard}) or ({positive} and exact(result, sqrt(value)))"},
    ])


def check_f32_sqrt_core(client):
    edition = "2.5.8.1.1"
    workspace = client.call("create_package", {"name": "f32_sqrt_core", "language_version": edition})
    version = {"op": "set_version", "version": "1", "expected_version": None}
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "prove-f32-root", [
        version, *declarations("even", 0), *declarations("odd", 1),
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert report["ok"], report
    hashes = {edited["identities"][name] for name in ("even", "odd")}
    checks = [
        row for row in report["report"]["floating_checks"]
        if row["implementation_hash"] in hashes
    ]
    assert {(row["implementation_hash"], row["kind"]) for row in checks} == {
        (implementation, kind) for implementation in hashes
        for kind in ("body_conformance", "public_refinement")
    }, checks
    assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions") for row in checks), checks
    client.call("commit_workspace", scope(edited))

    invalid = client.call("create_package", {"name": "f32_sqrt_core_invalid", "language_version": edition})
    edited = client.call("apply_change_set", apply_request(invalid["workspace_id"], 0, "reject-f32-root", [
        version,
        *declarations("truncate", 0, round_to_nearest=False),
        *declarations("wrong_sign", 0, positive_root=False),
    ]))
    rejected = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = rejected["verification"]["failures"]
    assert {(row["function"]["impl_hash"], row["kind"]) for row in failures} == {
        (edited["identities"]["truncate"], "body-postcondition"),
        (edited["identities"]["wrong_sign"], "body-postcondition"),
    }, rejected
    for failure in failures:
        counterexample = failure["evidence"]["counterexample"]
        assert int(counterexample["value"]["bits"], 16) & 0xff800000 == 0x3f800000, counterexample
