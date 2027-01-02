"""Compare source-confirmed and unconfirmed I64 failures at a pinned scalar call."""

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
ERROR_FIXTURE = HERE.parent / "I64-ERROR-REFINEMENT-01/run.py"
ERRORS = runpy.run_path(str(ERROR_FIXTURE))
SUPPORT = ERRORS["SUPPORT"]
LOW, HIGH = ERRORS["LOW"], ERRORS["HIGH"]
N, VALUE, ERROR = (ERRORS[key] for key in ("N", "VALUE", "ERROR"))
combine, between = ERRORS["conjunction"], ERRORS["between"]
digest = SUPPORT["digest"]
local, scope, request = (SUPPORT[key] for key in ("local", "scope", "apply_request"))
CASES = {
    "forward_overflow": (HIGH, False, HIGH, "VERIFIED", "verified", None),
    "omit_caller_overflow": (HIGH, False, None, "REJECTED", "error", "body-postcondition"),
    "call_outside_required_domain": (HIGH, True, HIGH, "REJECTED", "error", "callee-precondition"),
    "abstract_extra_overflow": (HIGH - 1, False, HIGH, "UNKNOWN", "error", "body-postcondition"),
}


def author(client, name, required_guard, narrow, caller_guard):
    """Bind an exact called implementation and its required contract in the caller source."""
    contract = ERRORS["contract"]
    workspace = client.call("create_package", {"name": "rt33_call_error_" + name, "language_version": "2.5.8.1.1"})
    required = contract("required", HIGH - 2, required_guard)
    if narrow:
        required["rules"].append({"kind": "requires", "predicate": f"n < {HIGH}"})
    first = client.call("apply_change_set", request(workspace["workspace_id"], 0, "callee", [
        {"op": "set_version", "version": "1", "expected_version": None},
        contract("provided", HIGH - 3, HIGH), required, contract("caller_goal", HIGH - 2, caller_guard),
        {"op": "put_function", "id": "step", "signature": "(n: I64) -> I64", "canonical_body": SUPPORT["STEP"],
         "provided_contract": local("provided")},
    ]))
    ids = first["identities"]
    body = f'{{ return call("{ids["step"]}", "{ids["required"]}", n); }}'
    second = client.call("apply_change_set", request(workspace["workspace_id"], 1, "caller", [
        {"op": "put_function", "id": "caller", "signature": "(n: I64) -> I64", "canonical_body": body,
         "provided_contract": ids["caller_goal"]},
        {"op": "put_interface", "id": "api", "name": "f", "public_contract": ids["caller_goal"]},
        {"op": "bind", "interface": local("api"), "implementation": local("caller"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_forward_overflow"}},
    ]))
    return second, ids | second["identities"], body


def alias_for(report, implementation, required, provided):
    """Resolve the generated procedure through the reported source identities."""
    identity = {"implementation_hash": implementation, "required_or_public_contract_hash": required,
                "provided_contract_hash": provided}
    alias, = (name for name, value in report["identities"].items() if value == identity)
    return alias


def call_probes(program, caller, callee, case):
    """Check emitted call forwarding and compare symbolic and concrete outcome obligations."""
    required_guard, narrow, caller_guard, status, _, failure = case
    callee_alias = callee["function"]
    caller_clauses = SUPPORT["extract"](program, caller)
    callee_clauses = SUPPORT["extract"](program, callee)
    pattern = rf"^procedure {caller['body_procedure']}\([^\n]*\n(?:  (?:requires|ensures) [^\n]+\n)+\{{\n(.*?)^\}}"
    commands = re.search(pattern, program, re.MULTILINE | re.DOTALL)
    assert commands, caller["function"]
    code = commands[1].splitlines()
    call_prefix = f'  assert {{:msg "callee public precondition: {callee_alias}"}} '
    assert code[:4] == ["  var tmp_0: int;", "  var tmp_1: int;", "  result_value := 0;", "  result_error := 0;"]
    assert code[4].startswith(call_prefix) and code[4].endswith(";")
    assert code[5:] == [f"  call tmp_0, tmp_1 := required_body_{callee_alias}(arg_0);",
                        "  if (tmp_1 != 0) { result_error := tmp_1; return; }", "  result_value := tmp_0;",
                        "  return;", "  assert false;"]
    asserted = SUPPORT["Expressions"](code[4][len(call_prefix):-1]).complete()
    caller_pre = caller_clauses["body_pre"]
    caller_post = caller_clauses["body_post"]
    required_pre = callee_clauses["required_pre"]
    required_post = callee_clauses["required_post"]
    argument_range = between(N, LOW, HIGH)
    result_range = between(VALUE, LOW, HIGH)
    public_inputs = f"(<= {HIGH - 2} {N})"
    required_inputs = combine([public_inputs, f"(< {N} {HIGH})"]) if narrow else public_inputs
    formulas = {
        "entry-precondition": (caller_pre, combine([argument_range, public_inputs])),
        "asserted-precondition": (asserted, required_inputs),
        "callee-declaration-precondition": (required_pre, combine([argument_range, required_inputs])),
        "callee-declaration-postcondition": (required_post, combine([result_range, ERRORS["postcondition"](required_guard)])),
        "caller-postcondition": (caller_post, combine([result_range, ERRORS["postcondition"](caller_guard)])),
    }
    probes = {role: (f"(not (= {actual} {intended}))", "unsat") for role, (actual, intended) in formulas.items()}
    # Interpret the checked forwarding commands, where the value slot remains zero on an error return.
    forwarded = f"(let (({VALUE} (ite (= {ERROR} 0) {VALUE} 0))) {caller_post})"
    symbolic = [caller_pre, asserted, required_pre, required_post]
    concrete = f"(or (and (< {N} {HIGH}) {ERRORS['SUCCESS']}) (and (= {N} {HIGH}) (= {ERROR} 1) (= {VALUE} 0)))"
    probes.update({
        "call-precondition-failure": (combine([caller_pre, f"(not {asserted})"]), "sat" if narrow else "unsat"),
        "abstract-caller-postcondition-failure": (combine([*symbolic, f"(not {forwarded})"]),
                                                   "sat" if failure == "body-postcondition" else "unsat"),
        "concrete-caller-postcondition-failure": (combine([caller_pre, asserted, concrete, f"(not {forwarded})"]),
                                                   "sat" if failure == "body-postcondition" and status == "REJECTED"
                                                   else "unsat"),
        "admissible-normal-return": (combine([*symbolic, concrete, f"(= {N} {HIGH - 1})", f"(= {ERROR} 0)", forwarded]),
                                      "sat"),
    })
    if failure == "body-postcondition":
        n = HIGH - 1 if status == "UNKNOWN" else HIGH
        probes["abstract-overflow-at-reported-input"] = (
            combine([*symbolic, f"(= {N} {n})", f"(= {ERROR} 1)", f"(not {forwarded})"]), "sat")
    return probes


def observe(client, name, case, scratch, files, z3):
    """Check exact caller and callee obligations and preserve backend and publication outcomes."""
    required_guard, narrow, caller_guard, status, body_status, failure = case
    edited, ids, body = author(client, name, required_guard, narrow, caller_guard)
    verified = client.call("verify_workspace", scope(edited))
    report = verified["report"]["report"]
    caller_alias = alias_for(report, ids["caller"], ids["caller_goal"], ids["caller_goal"])
    callee_alias = alias_for(report, ids["step"], ids["required"], ids["provided"])
    caller, = (check for check in report["checks"] if check["function"] == caller_alias)
    callee, = (check for check in report["checks"] if check["function"] == callee_alias)
    assert callee["body"] == callee["refinement"] == caller["refinement"] == "verified"
    assert report["calls"] == [{"caller_impl_hash": ids["caller"], "callee_impl_hash": ids["step"],
                               "required_contract_hash": ids["required"]}]
    assert (report["status"], caller["body"]) == (status, body_status), (name, report["status"], caller)
    witnesses = caller.get("body_counterexamples", [])
    assert {item["kind"] for item in witnesses} == ({failure} if failure else set()), (name, witnesses)
    if failure:
        witness, = witnesses
        unconfirmed = status == "UNKNOWN"
        assert witness["arguments"] == {"n": HIGH - 1 if unconfirmed else HIGH}
        assert witness["status"] == ("unconfirmed" if unconfirmed else "confirmed-source")
        assert witness["observed_outcome"] == ({"error": None, "value": HIGH} if unconfirmed else
                                                {"error": ERRORS["OVERFLOW"], "value": None})
        assert witness.get("invalid_call") == ({"callee": callee_alias, "arguments": {"n": HIGH}}
                                                if narrow else None)
    projected = sorted({item["kind"] for item in verified["failures"]})
    assert projected == ([failure] if status == "REJECTED" else []), (name, projected)
    source_id = report["boogie_source_sha256"]
    program = (scratch / f"{source_id}.bpl").read_bytes()
    assert digest(program) == source_id
    (files / f"{name}.bpl").write_bytes(program)
    query = files / f"{name}.smt2"
    checks = SUPPORT["solve"](z3, call_probes(program.decode(), caller, callee, case), query)
    published = client.call("commit_workspace", scope(edited), succeeds=status == "VERIFIED")
    if status != "VERIFIED":
        assert published["code"] == "VerificationFailed"
    else:
        bindings = json.loads((Path(published["package_path"]) / "bindings.json").read_text())
        binding, = (item for item in bindings if item["interfaceHash"] == ids["api"])
        assert binding["implHash"] == ids["caller"]
    return {"identities": ids, "caller_alias": caller_alias, "callee_alias": callee_alias,
            "canonical_source_sha256": digest(body.encode()), "boogie_sha256": source_id,
            "status": status, "caller_body": body_status, "projected_failure_kinds": projected,
            "witnesses": witnesses, "published": status == "VERIFIED",
            "smt2_sha256": digest(query.read_bytes()), "z3_checks": checks}


def main():
    """Capture real named Toolchain checks for the four pinned calls."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "z3"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.mkdir()
    with TemporaryDirectory(prefix="llmlang-i64-call-error-") as folder:
        scratch = Path(folder)
        env = {"BOOGIE": str(SUPPORT["WRAPPER"]), "LLMLANG_REAL_BOOGIE": str(args.boogie),
               "Z3": str(args.z3), "LLMLANG_BPL_CAPTURE": folder}
        try:
            with patch.dict(os.environ, env), SUPPORT["server"](args.server, scratch / "server") as client:
                observations = {name: observe(client, name, case, scratch, args.output, args.z3)
                                for name, case in CASES.items()}
        finally:
            SUPPORT["shutdown_suite_daemons"]()
    print(json.dumps({"server_revision": SUPPORT["PIN"], "language_version": "2.5.8.1.1",
                      "python": platform.python_version(), "observations": observations,
                      "tools_sha256": {key: digest(getattr(args, key).read_bytes()) for key in ("server", "boogie", "z3")},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes())
                                         for path in (Path(__file__), ERROR_FIXTURE, ERRORS["FIXTURE"], SUPPORT["WRAPPER"])},
                     }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
