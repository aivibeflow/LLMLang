"""Verify decimal providers and the plain wrappers’ exact call edges."""

import json
from pathlib import Path

from decimal_package import (
    DIGITS_BODY, DIGITS_CONTRACT, PACKAGE, WRITE_CONTRACT, WRITE_DIGITS_BODY, author, digit_formula,
)
from mcp_e2e import DRAFT, read_object


def check_decimal(client, _directory=None):
    builtin = client.call("import_package", {"path": str(DRAFT / "packages" / "builtin")})
    correct = author(client.call, builtin_version=builtin["version"])
    report = client.call("verify_workspace", correct)["report"]
    assert report["ok"], report
    checks = report["report"]["record_result_checks"]
    assert {"body_conformance", "public_refinement"} <= {row["kind"] for row in checks}, checks
    assert all(row["status"] == "VERIFIED" for row in checks), checks
    suffix = [row for row in report["report"]["sequence_checks"] if row["predicate"] == WRITE_CONTRACT]
    assert {"body_conformance", "public_refinement"} <= {row["kind"] for row in suffix}, suffix
    assert all(row["status"] == "VERIFIED" for row in suffix), suffix
    package = client.call("commit_workspace", correct)
    check_composition(client, package, checks, suffix)

    least_digit = f"({digit_formula(0, 'u64')}) as U8"
    incorrect = author(client.call, "incorrect-digit", DIGITS_BODY.replace(
        least_digit, f"({digit_formula(0, 'u64')} + 1u64) as U8",
    ))
    rejected = client.call("commit_workspace", incorrect, succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    report = rejected["verification"]["report"]["report"]
    assert report["status"] == "REJECTED", report
    body = next(row for row in report["record_result_checks"] if row["kind"] == "body_conformance")
    assert body["result"]["digit_00"] != body["expected"]["digit_00"], body

    overflowing = author(
        client.call, "out-of-range-digit", DIGITS_BODY.replace(least_digit, "256u64 as U8"),
        DIGITS_CONTRACT.replace(f"digit_00 = {digit_formula(0)}", "digit_00 = 256"),
    )
    rejected = client.call("commit_workspace", overflowing, succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    report = rejected["verification"]["report"]["report"]
    assert report["status"] == "REJECTED", report
    body = next(row for row in report["record_result_checks"] if row["kind"] == "body_conformance")
    assert str(body["result"]["digit_00"]) == str(body["expected"]["digit_00"]) == "256", body

    for version, before, after in (
        ("drop-first-nonzero", "ascii[first] == 48u8", "ascii[first] != 48u8"),
        ("repeat-first-digit", "dst[end] = ascii[first]", "dst[end] = ascii[0]"),
    ):
        mutated = author(client.call, version, suffix_body=WRITE_DIGITS_BODY.replace(before, after))
        rejected = client.call("commit_workspace", mutated, succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        checks = rejected["verification"]["report"]["report"]["sequence_checks"]
        assert any(row["predicate"] == WRITE_CONTRACT and row["kind"] == "body_conformance"
                   and row.get("reason") == "a verification condition has a countermodel"
                   for row in checks), checks


def check_composition(client, package, digit_proofs, suffix_proofs):
    path = Path(package["package_path"])
    interfaces = {row["name"]: row["interfaceHash"]
                  for row in json.loads((path / "interfaces.json").read_text())}
    bindings = {row["interfaceHash"]: row["implHash"]
                for row in json.loads((path / "bindings.json").read_text())}
    functions = {name: bindings[interfaces[f"{PACKAGE}.{name}"]]
                 for name in ("digits", "write_digits", "write", "to_string")}
    for name, proofs in (("digits", digit_proofs), ("write_digits", suffix_proofs)):
        assert any(row["kind"] == "body_conformance" and row["implementation_hash"] == functions[name]
                   for row in proofs), proofs

    def callees(name):
        uri = f"llmlang://snapshot/{package['snapshot_id']}/object/functions/{functions[name]}"
        return {edge["uri"].rsplit("/", 1)[-1] for edge in read_object(client, uri)["outgoing"]
                if edge["relation"] == "Callee"}

    assert callees("write") == {functions["digits"], functions["write_digits"]}
    assert functions["write"] in callees("to_string")
