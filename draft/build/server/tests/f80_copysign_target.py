"""Verify an ordinary F80 sign-copying implementation over canonical encodings."""

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope


SOURCE = DRAFT / "src/server/upgrade/f80_copysign.llm"
SIGNATURE = "(magnitude: F80, sign: F80) -> F80"
PREDICATE = (
    "sign_exponent(result) == ((sign_exponent(magnitude) & 0x7fff) | (sign_exponent(sign) & 0x8000))"
    " and significand(result) == significand(magnitude)"
)


def check_f80_copysign(client):
    body = SOURCE.read_text(encoding="utf-8").strip()
    version = {"op": "set_version", "version": "1", "expected_version": None}
    rules = [{"kind": "ensures", "predicate": PREDICATE}]

    def author(name, functions):
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        operations = [version]
        for symbol, source in functions.items():
            operations.extend(declare(symbol, SIGNATURE, source, rules))
        return client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], name, operations,
        ))

    raw = client.call("create_package", {"name": "retired_f80_sign_copy", "language_version": "2.5.8.1.1"})
    refused = client.call("apply_change_set", apply_request(
        raw["workspace_id"], raw["revision"], "retired-f80-copysign", [
            version, *declare("retired", SIGNATURE, "{ builtin__copysign_f80(magnitude, sign) }", rules),
        ],
    ), succeeds=False)
    assert "Use libm::copysign_f80" in refused["message"], refused

    correct = author("f80_sign_copy", {"copy_sign": body})
    report = client.call("verify_workspace", scope(correct))["report"]
    assert report["ok"], report
    identity = correct["identities"]["copy_sign"]
    proofs = {row["kind"]: row for row in report["report"]["floating_checks"]
              if row["implementation_hash"] == identity}
    assert {"body_conformance", "public_refinement"} <= proofs.keys(), proofs
    assert all(proofs[kind]["status"] == "VERIFIED" and not proofs[kind].get("primitive_assumptions")
               for kind in ("body_conformance", "public_refinement")), proofs
    client.call("commit_workspace", scope(correct))

    invalid = author("f80_sign_copy_mutants", {
        "wrong_sign": body.replace("f80::sign_exponent(sign)", "f80::sign_exponent(magnitude)"),
        "wrong_significand": body.replace("f80::significand(magnitude)", "f80::significand(magnitude) ^ 1u64"),
    })
    rejected = client.call("commit_workspace", scope(invalid), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = {row["function"]["impl_hash"]: row for row in rejected["verification"]["failures"]
                if row["kind"] == "body-postcondition"}
    assert set(failures) == {invalid["identities"][name] for name in ("wrong_sign", "wrong_significand")}, rejected
    sign_failure = failures[invalid["identities"]["wrong_sign"]]["evidence"]["counterexample"]
    sign_bit = 1 << 79
    assert (int(sign_failure["result"]["bits"], 16) ^ int(sign_failure["sign"]["bits"], 16)) & sign_bit
    word_failure = failures[invalid["identities"]["wrong_significand"]]["evidence"]["counterexample"]
    significand = (1 << 64) - 1
    assert (int(word_failure["result"]["bits"], 16) ^ int(word_failure["magnitude"]["bits"], 16)) & significand == 1
