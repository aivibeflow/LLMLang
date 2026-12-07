"""Prove all sixteen F80 integer converters and refuse each incorrect body."""

from f80_integer_narrowing_package import implementations
from fp8_widening_target import declare
from mcp_e2e import apply_request, scope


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
    for start in range(0, len(functions), 4):
        selected = functions[start:start + 4]
        edited = edits(client, f"f80_narrowing_{start}", selected)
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
        if result.startswith("Option<"):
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
