"""Prove exact integer widenings into canonical F80 using ordinary package bodies."""

import json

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
    client.call("commit_workspace", scope(edited))

    bad_name = "f80_integer_bad"
    correct = list(implementations(bad_name))
    mutations = []
    for name, word, body in correct:
        if word == "U64":
            mutated = body.replace("0x403eu16 - shift", "0x403du16 - shift")
        elif word == "I64":
            mutated = body.replace(" | 0x8000u16", "")
        else:
            wide = word[0] + "64"
            mutated = body.replace(f"value as {wide}", f"0{wide.lower()}")
        assert mutated != body
        mutations.append((f"wrong_{name}", word, mutated))
    bad = author(client, bad_name, [*correct, *mutations])
    rejected = client.call("commit_workspace", scope(bad), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = {row["function"]["impl_hash"]: row for row in rejected["verification"]["failures"]
                if row["kind"] == "body-postcondition"}
    assert set(failures) == {bad["identities"][name] for name, _, _ in mutations}, rejected
    for name, word, _ in mutations:
        counterexample = failures[bad["identities"][name]]["evidence"]["counterexample"]
        assert counterexample["value"]["type"] == word, counterexample
        assert counterexample["result"]["type"] == "F80", counterexample


def check_f80_integer_provider(client, builtin_path=None, libm_path=None):
    if builtin_path is None:
        builtin_path = DRAFT / "packages/builtin"
    if libm_path is None:
        libm_path = DRAFT / "packages/libm"
    client.call("import_package", {"path": str(builtin_path)})
    provider = client.call("import_package", {"path": str(libm_path)})
    active_builtin = json.loads((builtin_path / "interfaces.json").read_text(encoding="utf-8"))
    builtin_names = {row["name"] for row in active_builtin}
    def rows(table):
        return json.loads((libm_path / f"{table}.json").read_text(encoding="utf-8"))

    interfaces = {row["name"]: row["interfaceHash"] for row in rows("interfaces")}
    bindings = {row["interfaceHash"]: row["implHash"] for row in rows("bindings")}
    functions = {row["implHash"]: row for row in rows("functions")}
    workspace = client.call("open_workspace", {"snapshot_id": provider["snapshot_id"]})
    report = client.call("verify_workspace", scope(workspace))["report"]
    assert report["ok"], report
    checked = {(row["implementation_hash"], row["kind"])
               for row in report["report"]["floating_checks"]
               if row["status"] == "VERIFIED" and not row.get("primitive_assumptions")}
    forbidden = client.call("create_package", {"name": "retired_f80_widening", "language_version": "2.5.8.1.1"})
    for name, word, body in implementations("libm"):
        assert f"builtin.{name}" not in builtin_names
        implementation = bindings[interfaces[f"libm.{name}"]]
        assert functions[implementation]["canonicalBody"] == body, (name, word)
        assert {(implementation, kind) for kind in ("body_conformance", "public_refinement")} <= checked
        rejected = client.call("apply_change_set", apply_request(forbidden["workspace_id"], 0, name, [
            VERSION,
            *declare(name, f"(value: {word}) -> F80", f"{{ builtin__{name}(value) }}", []),
        ]), succeeds=False)
        assert rejected["code"] == "ValidationFailed" and f"Use libm::{name}" in rejected["message"], rejected
