"""Replay production I64 error order and compare each outcome with a mathematical relation."""

import argparse
import json
import os
from pathlib import Path
import platform
import re
import runpy
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SCALAR = HERE.parent / "I64-PUBLIC-REFINEMENT-01/run.py"
WIDE = HERE.parent / "SCALAR-WIDE-CORRESPONDENCE-01/run.py"
SUPPORT = runpy.run_path(str(SCALAR))
REPLAY = runpy.run_path(str(WIDE))
LOW, HIGH = SUPPORT["I64_MIN"], SUPPORT["I64_MAX"]
REFERENCE = "{ return (n + 1) / d; }"
MOVED = "{ if d == 0 { return n / d; } return (n + 1) / d; }"
CASES = {
    "reference": (REFERENCE, False, "verified", "verified"),
    "moved_zero_check": (MOVED, False, "error", "verified"),
    "weakened_provider": (REFERENCE, True, "verified", "error"),
}
DOMAIN = f"{LOW} <= arg_0 && arg_0 <= {HIGH} && 0 <= arg_1 && arg_1 <= 1"
SIG = "arg_0: int, arg_1: int) returns (result_value: int, result_error: int)"
OVERFLOW = {"error": "ArithmeticOverflow", "value": None}
ZERO = {"error": "DivisionByZero", "value": None}


def contract(name, broad):
    """Bind separately distinguishable overflow and division-by-zero outcomes."""
    return {"op": "put_contract", "id": name, "rules": [
        {"kind": "requires", "predicate": "0 <= d <= 1"},
        {"kind": "ensures", "predicate": "d == 1 and result == n + 1"},
        {"kind": "error_declaration", "error_label": OVERFLOW["error"]},
        {"kind": "error_guard", "error_label": OVERFLOW["error"], "predicate": f"n == {HIGH}"},
        {"kind": "error_declaration", "error_label": ZERO["error"]},
        {"kind": "error_guard", "error_label": ZERO["error"],
         "predicate": "d == 0" if broad else f"d == 0 and n < {HIGH}"},
    ]}


def workspace(client, name, body, broad):
    """Bind the exact typed function, declared contract and public interface in a real workspace."""
    local = SUPPORT["local"]
    workspace = client.call("create_package", {"name": "rt33_dual_" + name, "language_version": "2.5.8.1.1"})
    return client.call("apply_change_set", SUPPORT["apply_request"](workspace["workspace_id"], 0, "bind", [
        {"op": "set_version", "version": "1", "expected_version": None},
        contract("public", False), contract("provided", broad),
        {"op": "put_function", "id": "f", "signature": "(n: I64, d: I64) -> I64", "canonical_body": body,
         "provided_contract": local("provided")},
        {"op": "put_interface", "id": "api", "name": "f", "public_contract": local("public")},
        {"op": "bind", "interface": local("api"), "implementation": local("f"), "expected_implementation": None},
    ]))


def outcomes(*, moved=False, broad=False):
    """Specify tag precedence and normal results without relying on the generated quotient helper."""
    overflow_divisor = " && arg_1 == 1" if moved else ""
    zero_input = "" if broad or moved else f" && arg_0 < {HIGH}"
    return (f"(result_error == 0 && arg_1 == 1 && result_value - arg_0 == 1) || "
            f"(result_error == 1 && arg_0 == {HIGH}{overflow_divisor}) || "
            f"(result_error == 2 && arg_1 == 0{zero_input})")


def checked_signatures(section, signature):
    """Retain every contract clause of a complete captured procedure declaration."""
    actual, *clauses = section.strip().splitlines()
    assert actual.rstrip(";") == signature and clauses
    pre, post = [], []
    for clause in clauses:
        match = re.fullmatch(r"  (requires|ensures) (.+);", clause)
        assert match, clause
        family, value = match.groups()
        (pre if family == "requires" else post).append(f"({value})")
    assert len(pre) == len(post) == 2
    return " && ".join(pre), " && ".join(post)


def symbolic(source, target, name, broad, tools, files):
    """Recheck unchanged commands and compare captured contract declarations over unconstrained integers."""
    headers = re.split(r"^procedure (\w+)\(", source, flags=re.M)
    procedures = dict(zip(headers[1::2], headers[2::2], strict=True))
    body_id = target["body_procedure"]
    header, commands = procedures[body_id].split("\n{\n", 1)
    commands = commands.rstrip()
    assert commands.endswith("\n}") and commands.count("quotient(") >= 1
    body_pre, body_post = checked_signatures(header, SIG)
    public_pre, public_post = checked_signatures(procedures["required_" + body_id], SIG)
    moved = name == "moved_zero_check"
    claims = [
        ("full_observation", DOMAIN, outcomes(moved=moved), "verified"),
        ("success_control", f"arg_0 == {LOW} && arg_1 == 1",
         f"result_error == 0 && result_value == {LOW + 1}", "verified"),
        ("only_overflow_control", f"arg_0 == {HIGH} && arg_1 == 1", "result_error == 1", "verified"),
        ("only_zero_control", "arg_0 == 0 && arg_1 == 0", "result_error == 2", "verified"),
        ("overlap_control", f"arg_0 == {HIGH} && arg_1 == 0",
         f"result_error == {2 if moved else 1}", "verified"),
        ("overlap_nonvacuous", f"arg_0 == {HIGH} && arg_1 == 0", "false", "counterexample"),
        ("opposite_error_order", f"arg_0 == {HIGH} && arg_1 == 0",
         f"result_error == {1 if moved else 2}", "counterexample"),
    ]
    checks = [headers[0]]
    for label, inputs, post, _ in claims:
        checks.append(f"procedure {label}({SIG}\n  requires {inputs};\n  ensures {post};\n"
                      f"{{\n{commands}\n")
    output_range = f"{LOW} <= result_value && result_value <= {HIGH}"
    # The emitted ensures clauses are compared independently of the requires clauses.
    # A success value equal to n+1 and in range already excludes overflow at HIGH.
    guarantees = (
        f"({body_pre}) == ({DOMAIN})",
        f"({public_pre}) == ({DOMAIN})",
        f"({body_post}) == (({output_range}) && ({outcomes(broad=broad)}))",
        f"({public_post}) == (({output_range}) && ({outcomes()}))",
    )
    checks.append("procedure declared_relation(arg_0: int, arg_1: int, result_value: int, result_error: int)\n"
                  + "".join(f"  ensures {guarantee};\n" for guarantee in guarantees) + "{\n}\n")
    expected = {label: status for label, _, _, status in claims}
    expected["declared_relation"] = "verified"
    return REPLAY["check"](tools.boogie, tools.z3, files, f"{name}.replay", "\n".join(checks), expected)


def observations(client, tools, scratch, name, case):
    """Check productions verdicts, source confirmations and the commit gate."""
    body, broad, body_status, refinement_status = case
    changed = workspace(client, name, body, broad)
    ids = changed["identities"]
    scope = SUPPORT["scope"](changed)
    verified = client.call("verify_workspace", scope)
    report = verified["report"]["report"]
    binding = {"implementation_hash": ids["f"], "required_or_public_contract_hash": ids["public"],
               "provided_contract_hash": ids["provided"]}
    alias, = (key for key, value in report["identities"].items() if value == binding)
    target, = (row for row in report["checks"] if row["function"] == alias)
    assert (target["body"], target["refinement"]) == (body_status, refinement_status)
    accepted = name == "reference"
    assert report["status"] == ("VERIFIED" if accepted else "REJECTED")
    arguments = {"d": 0, "n": HIGH}
    body_witnesses = target.get("body_counterexamples", [])
    refinement_witnesses = target.get("refinement_counterexamples", [])
    assert body_witnesses == ([{"arguments": arguments, "kind": "body-postcondition",
                               "observed_outcome": ZERO, "status": "confirmed-source"}]
                              if name == "moved_zero_check" else [])
    assert refinement_witnesses == ([{"arguments": arguments, "kind": "provider-guarantee", "model_outcome": ZERO,
                                    "observed_outcome": OVERFLOW, "status": "confirmed-contract"}]
                                    if name == "weakened_provider" else [])
    source_hash = report["boogie_source_sha256"]
    source = (scratch / f"{source_hash}.bpl").read_bytes()
    assert SUPPORT["digest"](source) == source_hash
    (tools.generated / f"{name}.bpl").write_bytes(source)
    replay = symbolic(source.decode(), target, name, broad, tools, tools.generated)
    publication = client.call("commit_workspace", scope, succeeds=accepted)
    if accepted:
        bindings = json.loads((Path(publication["package_path"]) / "bindings.json").read_text())
        bound, = (row for row in bindings if row["interfaceHash"] == ids["api"])
        assert bound["implHash"] == ids["f"]
    else:
        assert publication["code"] == "VerificationFailed"
    return {"binding": ids, "body": body_status, "refinement": refinement_status, "published": accepted,
            "body_witnesses": body_witnesses, "refinement_witnesses": refinement_witnesses,
            "boogie_sha256": source_hash, "replay": replay}


def main():
    """Capture generated programs and evidence after normal authoring and verification."""
    args = argparse.ArgumentParser(description=__doc__)
    for key in ("server", "boogie", "z3"):
        args.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    args.add_argument("generated", type=Path)
    tools = args.parse_args()
    tools.generated.mkdir()
    with TemporaryDirectory(prefix="llmlang-two-errors-") as folder:
        scratch = Path(folder)
        env = {"BOOGIE": str(SUPPORT["WRAPPER"]), "LLMLANG_REAL_BOOGIE": str(tools.boogie),
               "Z3": str(tools.z3), "LLMLANG_BPL_CAPTURE": folder}
        try:
            with patch.dict(os.environ, env), SUPPORT["server"](tools.server, scratch / "state") as client:
                results = {name: observations(client, tools, scratch, name, case) for name, case in CASES.items()}
        finally:
            SUPPORT["shutdown_suite_daemons"]()
    digest = SUPPORT["digest"]
    print(json.dumps({
        "python": platform.python_version(), "server_revision": SUPPORT["PIN"], "language_version": "2.5.8.1.1",
        "tools_sha256": {key: digest(getattr(tools, key).read_bytes()) for key in ("server", "boogie", "z3")},
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes())
                           for path in (Path(__file__), SCALAR, WIDE, SUPPORT["WRAPPER"])},
        "results": results,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
