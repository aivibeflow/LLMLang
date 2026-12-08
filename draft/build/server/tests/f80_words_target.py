"""Prove exact canonical F80 word access and reject a sign-changing round trip."""

from fp8_widening_target import declare
from mcp_e2e import apply_request, scope


ROUND_TRIP = (
    "sign_exponent(result) == sign_exponent(value) and significand(result) == significand(value)"
)
CANONICAL = (
    "((head & 0x7fff) == 0 and (mantissa & 0x8000000000000000) == 0)"
    " or ((head & 0x7fff) != 0 and (mantissa & 0x8000000000000000) != 0)"
)


def check_f80_words(client):
    workspace = client.call("create_package", {"name": "f80_words", "language_version": "2.5.8.1.1"})
    version = {"op": "set_version", "version": "1", "expected_version": None}
    words = "(head: U16, mantissa: U64) -> F80"
    constructor = "{ f80::from_words(head, mantissa) }"
    model = "f80_from_words(head, mantissa)"
    same_words = (f"sign_exponent(result) == sign_exponent({model})"
                  f" and significand(result) == significand({model})")
    authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "F80-words", [
        version,
        *declare("roundtrip", "(value: F80) -> F80",
                 "{ f80::from_words(f80::sign_exponent(value), f80::significand(value)) }",
                 [{"kind": "ensures", "predicate": ROUND_TRIP}]),
        *declare("constructor_model", words, constructor, [
            {"kind": "ensures", "predicate": same_words},
        ]),
        *declare("canonical", words, constructor, [
            {"kind": "requires", "predicate": CANONICAL},
            {"kind": "ensures", "predicate": "sign_exponent(result) == head and significand(result) == mantissa"},
        ]),
        *declare("noncanonical", words, constructor, [
            {"kind": "requires", "predicate": f"not ({CANONICAL})"},
            {"kind": "ensures", "predicate": "sign_exponent(result) == 0x7fff and significand(result) == 0xc000000000000000"},
        ]),
    ]))
    report = client.call("verify_workspace", scope(authored))["report"]
    assert report["ok"], report
    checked = {(row["implementation_hash"], row["kind"])
               for row in report["report"]["floating_checks"]
               if row["status"] == "VERIFIED" and not row.get("primitive_assumptions")}
    assert {(authored["identities"][name], kind) for name in ("roundtrip", "constructor_model", "canonical", "noncanonical")
            for kind in ("body_conformance", "public_refinement")} <= checked, report
    client.call("commit_workspace", scope(authored))

    invalid = client.call("create_package", {"name": "f80_words_invalid", "language_version": "2.5.8.1.1"})
    mutant = client.call("apply_change_set", apply_request(invalid["workspace_id"], 0, "F80-wrong-sign", [
        version,
        *declare("mutant", "(value: F80) -> F80",
                 "{ f80::from_words(f80::sign_exponent(value) ^ 0x8000u16, f80::significand(value)) }",
                 [{"kind": "ensures", "predicate": ROUND_TRIP}]),
    ]))
    rejection = client.call("commit_workspace", scope(mutant), succeeds=False)
    assert rejection["code"] == "VerificationFailed", rejection
    assert any(row["kind"] == "body-postcondition" and row["function"]["impl_hash"] == mutant["identities"]["mutant"]
               for row in rejection["verification"]["failures"]), rejection
