"""Exercise published wide square-root contracts and the commit gate."""

import json

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope, published_verification_obligations


CASES = (
    ("f64", "F64", ("libm.sqrt_f64", "libm.sqrt"), "exact(result, sqrt(value))",
     "bitcast::<U64, F64>(bitcast::<F64, U64>(root) ^ 1u64)",
     "0x4010000000000000", "0x4000000000000001"),
    ("f80", "F80", ("libm.sqrt_f80", "libm.sqrtl"),
     "sign_exponent(result) == sign_exponent(sqrt(value)) and significand(result) == significand(sqrt(value))",
     "f80::from_words(f80::sign_exponent(root) ^ 1u16, f80::significand(root))",
     "0x40018000000000000000", "0x40018000000000000000"),
)


def author(client, package, *, mutate):
    workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for suffix, kind, _, guarantee, mutation, input_bits, _ in CASES:
        source = "2.0f64" if kind == "F64" else "f80::from_words(0x4000u16, 0x8000000000000000u64)"
        body = f"{{ let root = {source}; {mutation if mutate else 'root'} }}"
        if kind == "F80":
            head, significand = input_bits[:6], "0x" + input_bits[6:]
            domain = f"sign_exponent(value) == {head} and significand(value) == {significand}"
        else:
            domain = f"bits(value) == {input_bits}"
        operations.extend(declare(f"sqrt_{suffix}", f"(value: {kind}) -> {kind}", body, [
            {"kind": "requires", "predicate": domain},
            {"kind": "ensures", "predicate": guarantee},
        ]))
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, package, operations))


def check_wide_sqrt(client):
    client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    package = DRAFT / "packages/libm"
    libm = client.call("import_package", {"path": str(package)})
    built = client.call("build_package", {
        "snapshot_id": libm["snapshot_id"], "target": "linux-x86_64",
    })
    interfaces = {row["name"]: row for row in json.loads((package / "interfaces.json").read_text())}
    bindings = {row["interfaceHash"]: row["implHash"]
                for row in json.loads((package / "bindings.json").read_text())
                if (row["arch"], row["os"]) == ("", "")}
    verified = published_verification_obligations(package)
    for _, _, aliases, *_ in CASES:
        first, second = (interfaces[name] for name in aliases)
        implementation = bindings[first["interfaceHash"]]
        assert implementation == bindings[second["interfaceHash"]]
        assert first["publicContractHash"] == second["publicContractHash"]
        assert {(implementation, kind) for kind in ("body_conformance", "public_refinement")} <= verified
        assert built["exports"][aliases[0]] == built["exports"][aliases[1]]

    correct = author(client, "wide_sqrt_consumer", mutate=False)
    report = client.call("verify_workspace", scope(correct))["report"]
    expected = {correct["identities"][f"sqrt_{suffix}"] for suffix, *_ in CASES}
    assert report["ok"], report
    assert expected <= {row["implementation_hash"] for row in report["report"]["floating_checks"]
                        if row["kind"] == "body_conformance" and row["status"] == "VERIFIED"
                        and not row.get("primitive_assumptions")}, report
    client.call("commit_workspace", scope(correct))

    incorrect = author(client, "wide_sqrt_incorrect", mutate=True)
    refusal = client.call("commit_workspace", scope(incorrect), succeeds=False)
    assert refusal["code"] == "VerificationFailed", refusal
    failures = {row["function"]["impl_hash"]: row for row in refusal["verification"]["failures"]
                if row["kind"] == "body-postcondition"}
    assert set(failures) == {incorrect["identities"][f"sqrt_{suffix}"] for suffix, *_ in CASES}, refusal
    for suffix, kind, _, _, _, input_bits, result_bits in CASES:
        witness = failures[incorrect["identities"][f"sqrt_{suffix}"]]["evidence"]["counterexample"]
        assert witness["value"] == {"type": kind, "bits": input_bits}, witness
        assert witness["result"] == {"type": kind, "bits": result_bits}, witness
