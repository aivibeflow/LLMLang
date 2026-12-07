"""Prove exact integer widenings into canonical F80 using ordinary package bodies."""

from fp8_widening_target import declare
from mcp_e2e import DRAFT, apply_request, scope


VERSION = {"op": "set_version", "version": "1", "expected_version": None}
EXACT = "exact(value, result) and (value != 0 or sign_exponent(result) == 0)"


def implementations(package):
    for word in ("U64", "I64"):
        source = DRAFT / "src/server/upgrade" / f"{word.lower()}_to_f80.llm"
        body = source.read_text(encoding="utf-8").strip().replace("libm::", f"{package}::")
        yield f"from_{word.lower()}_f80", word, body
    for width in (8, 16, 32):
        for family in ("U", "I"):
            word = f"{family}{width}"
            wide = f"{family}64"
            yield (
                f"from_{word.lower()}_f80",
                word,
                f"{{ {package}::from_{wide.lower()}_f80(value as {wide}) }}",
            )


def author(client, package, functions):
    work = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    operations = [VERSION]
    for name, word, body in functions:
        operations.extend(declare(name, f"(value: {word}) -> F80", body, [
            {"kind": "ensures", "predicate": EXACT},
        ]))
    return client.call("apply_change_set", apply_request(
        work["workspace_id"], work["revision"], "f80-integer-widening", operations,
    ))


def check_f80_integer_widening(client):
    package = "f80_integer_widening"
    functions = list(implementations(package))
    edited = author(client, package, functions)
    report = client.call("verify_workspace", scope(edited))["report"]
    assert report["ok"], report
    checked = report["report"]["floating_checks"]
    for name, _, _ in functions:
        implementation = edited["identities"][name]
        checks = [row for row in checked if row["implementation_hash"] == implementation
                  and row["kind"] in {"body_conformance", "public_refinement"}]
        assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
        assert all(row["status"] == "VERIFIED" and not row.get("primitive_assumptions")
                   for row in checks), checks

    name, word, body = functions[0]
    mutated = body.replace("0x403eu16 - shift", "0x403du16 - shift")
    assert mutated != body
    bad = author(client, "f80_integer_bad", [(name, word, mutated)])
    rejected = client.call("commit_workspace", scope(bad), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    assert any(row["kind"] == "body-postcondition" and
               row["function"]["impl_hash"] == bad["identities"][name]
               for row in rejected["verification"]["failures"]), rejected
