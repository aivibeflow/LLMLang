"""Prove the F64 square root for a subnormal class using guarded contracts."""
from fp8_widening_target import declare
from mcp_e2e import apply_request, local, scope

SIGNATURE = "(value: F64) -> F64"
WIDTH = "0x000fffffffffffff"
RAW_CASE = "(bits(value) & 0xfffffffffff80000) == 0x80000"
ANCHOR = f"f64_from_bits((shift_left(bits(value), 33) & {WIDTH}) | 0x4000000000000000)"
ROOT = f"f64_from_bits((bits(result) & {WIDTH}) | 0x3ff0000000000000)"
CORE = f"exact({ROOT}, sqrt({ANCHOR}))"
ENCODING = f"bits(result) == ((bits({ROOT}) & {WIDTH}) | 0x1ef0000000000000)"
TRANSPORT = f"canonical_bits(sqrt(value)) == ((canonical_bits(sqrt({ANCHOR})) & {WIDTH}) | 0x1ef0000000000000)"
FINAL = "exact(result, sqrt(value))"
VERSION = {"op": "set_version", "version": "1", "expected_version": None}


def requirements(extra=None):
    facts = [{"kind": "requires", "predicate": RAW_CASE}]
    if extra:
        facts.append({"kind": "requires", "predicate": extra})
    return facts


def definitions(name, body, factors, extra=None):
    provided = requirements(extra) + [
        {"kind": "ensures", "predicate": f"not ({RAW_CASE}) or ({' and '.join('('+factor+')' for factor in factors)})"}
    ]
    public = requirements(extra) + [{"kind": "ensures", "predicate": factors[-1]}]
    ops = declare(name, SIGNATURE, body, provided)
    public_key = f"{name}_public"
    ops[2]["public_contract"] = local(public_key)
    return [{"op": "put_contract", "id": public_key, "rules": public}, *ops]


def core_body():
    fraction = (1 << 52) - 1
    lines = [
        "let raw = bitcast::<F64, U64>(value);",
        f"let anchor = ((raw << 33u64) & {fraction:#x}u64) | 0x4000000000000000u64;",
        "let source = bitcast::<F64, U64>(bitcast::<U64, F64>(anchor));",
        f"let mantissa = (source & {fraction}u64) | {1 << 52}u64;",
        "let significand = mantissa << 5u64;",
        f"let root_0 = {1 << 56}u64;",
        "let remainder_0 = significand - root_0;",
    ]
    for step in range(1, 57):
        previous = step - 1
        digit = f"{1 << (56 - step)}u64"
        lines.extend([
            f"let doubled_{step} = remainder_{previous} << 1u64;",
            f"let trial_{step} = (root_{previous} << 1u64) + {digit};",
            f"let difference_{step} = (doubled_{step} | {1 << 59}u64) - trial_{step};",
            f"let hit_{step} = difference_{step} & {1 << 58}u64 == 0u64;",
            f"let root_{step} = if hit_{step} {{ root_{previous} | {digit} }} else {{ root_{previous} }};",
            f"let remainder_{step} = (if hit_{step} {{ difference_{step} }} else {{ doubled_{step} }}) & {(1 << 58) - 1}u64;",
        ])
    lines.extend([
        "let sticky = if remainder_56 == 0u64 {root_56 & 1u64} else {1u64};",
        "let retained = (root_56 >> 1u64) | sticky;",
        "let truncated = (retained >> 3u64) & 0x001fffffffffffffu64;",
        "let bump = (retained & 4u64) != 0u64 && ((retained & 3u64) != 0u64 || (truncated & 1u64) != 0u64);",
        "let rounded = if bump { truncated + 1u64 } else { truncated };",
        f"let encoding = (rounded & {fraction:#x}u64) | 0x1ef0000000000000u64;",
        "bitcast::<U64, F64>(encoding)",
    ])
    return "{\n    " + "\n    ".join(lines) + "\n}"


def check_f64_sqrt_cuts(client):
    body = core_body()
    factors = [CORE, ENCODING, TRANSPORT, FINAL]
    workspace = client.call("create_package", {"name": "f64_modular", "language_version": "2.5.8.1.1"})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "positive", [
        VERSION, *definitions("root", body, factors),
    ]))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert report["ok"], report
    implementation = edited["identities"]["root"]
    floating = [row for row in report["report"]["floating_checks"] if row["implementation_hash"]==implementation]
    assert {row["kind"] for row in floating} == {"body_conformance", "public_refinement"}
    assert all(row["status"]=="VERIFIED" and not row.get("primitive_assumptions") for row in floating)
    client.call("commit_workspace", scope(edited))
    wrong = body.replace("if bump { truncated + 1u64 } else { truncated }", "truncated")
    assert wrong!=body
    workspace = client.call("create_package", {"name": "f64_modular_invalid", "language_version": "2.5.8.1.1"})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "negative", [
        VERSION, *definitions("root", wrong, factors, extra="bits(value) == 0x80000"),
    ]))
    refused = client.call("commit_workspace", scope(edited), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    assert any(row["kind"]=="body-postcondition" and row["function"]["impl_hash"]==edited["identities"]["root"]
               for row in refused["verification"]["failures"]), refused

