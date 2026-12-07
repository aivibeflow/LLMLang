"""Prove all sixteen F80 integer converters and refuse each incorrect body."""

import json

from f80_integer_narrowing_package import implementations
from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope


VERSION = {"op": "set_version", "version": "1", "expected_version": None}


def edits(client, package, functions):
    workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    operations = [VERSION]
    for name, result, body, rules in functions:
        operations.extend(declare(name, f"(value: F80) -> {result}", body, rules))
    return client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], package, operations,
    ))


def check_f80_integer_narrowing(client):
    functions = list(implementations())
    smaller = [entry for entry in functions if not entry[0].endswith("_i64_f80")]
    batches = [smaller[start:start + 4] for start in range(0, len(smaller), 4)]
    batches.extend([entry] for entry in functions if entry[0].endswith("_i64_f80"))
    for number, selected in enumerate(batches):
        edited = edits(client, f"f80_narrowing_{number}", selected)
        report = client.call("verify_workspace", scope(edited))["report"]
        if not report["ok"]:
            incomplete = [row for row in report["report"]["floating_checks"] if row["status"] != "VERIFIED"]
            assert incomplete and all(row["status"] == "UNKNOWN" and row.get("diagnostic") ==
                                      "verification time limit" for row in incomplete), report
            report = client.call("verify_workspace", scope(edited))["report"]
        assert report["ok"], report
        checks = {(row["implementation_hash"], row["kind"])
                  for row in report["report"]["floating_checks"]
                  if row["status"] == "VERIFIED" and not row.get("primitive_assumptions")}
        assert {(edited["identities"][name], kind) for name, _, _, _ in selected
                for kind in ("body_conformance", "public_refinement")} <= checks, report
        client.call("commit_workspace", scope(edited))

    mutants = []
    for name, result, body, rules in functions:
        if result == "Option<I64>":
            wrong = body.replace("significand == 0x8000000000000000u64",
                                 "significand >= 0x8000000000000000u64")
            domain = {"kind": "requires", "predicate": "value == -9223372036854775809.0"}
        elif result.startswith("Option<"):
            wrong = body.replace("!= significand", "== significand")
            domain = {"kind": "requires", "predicate": "value == 1.5"}
        else:
            lines = body.splitlines()
            assert lines[-1] == "}" and "magnitude" in lines[-2]
            lines[-2] = f"    0{result.lower()}"
            wrong = "\n".join(lines)
            domain = {"kind": "requires", "predicate": "value == 1"}
        assert wrong != body
        mutants.append((name, result, wrong, [domain, *rules]))
    edited = edits(client, "f80_narrowing_invalid", mutants)
    failed = client.call("commit_workspace", scope(edited), succeeds=False)
    assert failed["code"] == "VerificationFailed", failed
    evidence = {row["function"]["impl_hash"]: row["evidence"]["counterexample"]["result"]
                for row in failed["verification"]["failures"] if row["kind"] == "body-postcondition"}
    assert set(evidence) == {edited["identities"][name] for name, _, _, _ in mutants}, failed
    for name, result, _, _ in mutants:
        counterexample = evidence[edited["identities"][name]]
        assert counterexample["type"] == result, counterexample
        if result.startswith("Option<"):
            assert counterexample["variant"] == "Some", counterexample


def check_f80_integer_narrowing_provider(client):
    def rows(package, table):
        path = DRAFT / "packages" / package / f"{table}.json"
        return json.loads(path.read_text(encoding="utf-8"))

    builtin = {row["name"] for row in rows("builtin", "interfaces")}
    interfaces = {row["name"]: row for row in rows("libm", "interfaces")}
    bindings = {row["interfaceHash"]: row["implHash"] for row in rows("libm", "bindings")}
    functions = {row["implHash"]: row for row in rows("libm", "functions")}
    forbidden = client.call("create_package", {"name": "retired_f80_narrowing", "language_version": "2.5.8.1.1"})
    for name, result, body, _ in implementations():
        assert f"builtin.{name}" not in builtin
        interface = interfaces[f"libm.{name}"]
        implementation = functions[bindings[interface["interfaceHash"]]]
        assert implementation["canonicalBody"] == body
        assert implementation["providedContractHash"] == interface["publicContractHash"]
        rejected = client.call("apply_change_set", apply_request(forbidden["workspace_id"], 0, name, [
            VERSION,
            *declare(name, f"(value: F80) -> {result}", f"{{ builtin__{name}(value) }}", []),
        ]), succeeds=False)
        assert rejected["code"] == "ValidationFailed" and f"Use libm::{name}" in rejected["message"], rejected
