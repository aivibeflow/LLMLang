"""Check exact production Boogie compatibility clauses for I64 overflow outcomes."""

import argparse
import json
import os
from pathlib import Path
import platform
import runpy
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
FIXTURE = HERE.parent / "I64-PUBLIC-REFINEMENT-01/run.py"
SUPPORT = runpy.run_path(str(FIXTURE))
N, VALUE, ERROR = (SUPPORT[key] for key in ("N", "VALUE", "ERROR"))
LOW, HIGH = SUPPORT["I64_MIN"], SUPPORT["I64_MAX"]
digest, between, conjunction = (SUPPORT[key] for key in ("digest", "between", "conjunction"))
SUCCESS = f"(and (= {ERROR} 0) (= {VALUE} (+ {N} 1)))"
OVERFLOW = "ArithmeticOverflow"
CASES = {
    "matching_guards": (HIGH, HIGH, "verified", "verified"),
    "widened_provider_guard": (HIGH, HIGH - 1, "verified", "error"),
    "missing_public_tag": (None, HIGH, "verified", "error"),
    "impossible_provider_guard": (HIGH, HIGH + 1, "error", "verified"),
}


def contract(label, lower, guard):
    """Author a successful arithmetic outcome plus an optional guarded error."""
    rules = [{"kind": "requires", "predicate": f"n >= {lower}"},
             {"kind": "ensures", "predicate": "result == n + 1"}]
    if guard is not None:
        predicate = f"n >= {guard}" if guard <= HIGH else f"n > {HIGH}"
        rules.extend(({"kind": "error_declaration", "error_label": OVERFLOW},
                      {"kind": "error_guard", "error_label": OVERFLOW, "predicate": predicate}))
    return {"op": "put_contract", "id": label, "rules": rules}


def add_workspace(client, name, public, provided):
    """Create a real published interface candidate and bind the increment implementation."""
    local = SUPPORT["local"]
    workspace = client.call("create_package", {"name": "rt33_overflow_" + name, "language_version": "2.5.8.1.1"})
    return client.call("apply_change_set", SUPPORT["apply_request"](workspace["workspace_id"], 0, "bind", [
        {"op": "set_version", "version": "1", "expected_version": None},
        contract("public", HIGH - 2, public), contract("provided", HIGH - 3, provided),
        {"op": "put_function", "id": "f", "signature": "(n: I64) -> I64", "canonical_body": SUPPORT["STEP"],
         "provided_contract": local("provided")},
        {"op": "put_interface", "id": "api", "name": "f", "public_contract": local("public")},
        {"op": "bind", "interface": local("api"), "implementation": local("f"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_checked_overflow"}},
    ]))


def postcondition(guard):
    """Specify successful increment and the separate overflow relation for mathematical inputs."""
    if guard is None:
        return SUCCESS
    return f"(or {SUCCESS} (and (= {ERROR} 1) (<= {guard} {N})))"


def probes_for(actual, public, provided, refinement):
    """Compare exact predicates and check concrete normal, overflow and missing-outcome inputs."""
    inputs = between(N, LOW, HIGH)
    outputs = between(VALUE, LOW, HIGH)
    public_pre = f"(<= {HIGH - 2} {N})"
    provided_pre = f"(<= {HIGH - 3} {N})"
    public_post, provided_post = (postcondition(guard) for guard in (public, provided))
    intended = {
        "body_pre": conjunction([inputs, provided_pre]), "body_post": conjunction([outputs, provided_post]),
        "required_pre": conjunction([inputs, public_pre]), "required_post": conjunction([outputs, public_post]),
        "refinement_pre": conjunction([inputs, public_pre]), "assert_provider_pre": provided_pre,
        "assume_range": outputs, "assume_provider_post": provided_post, "assert_public_post": public_post,
    }
    assert actual.keys() == intended.keys()
    probes = {f"clause:{key}": (f"(not (= {actual[key]} {intended[key]}))", "unsat") for key in intended}
    path = [actual[key] for key in ("refinement_pre", "assert_provider_pre", "assume_range", "assume_provider_post")]
    disagreement = f"(not {actual['assert_public_post']})"
    probes.update({
        "public-input-rejected": (conjunction([path[0], f"(not {path[1]})"]), "unsat"),
        "public-outcome-disagreement": (conjunction([*path, disagreement]),
                                        "sat" if refinement == "error" else "unsat"),
        "ordinary-success": (conjunction([*path, f"(= {N} {HIGH - 1})", f"(= {VALUE} {HIGH})", f"(= {ERROR} 0)"]),
                             "sat"),
        "provider-outcome-at-overflow": (conjunction([*path, f"(= {N} {HIGH})"]),
                                         "unsat" if provided > HIGH else "sat"),
        "unknown-tag": (conjunction([*path, f"(= {ERROR} 2)"]), "unsat"),
    })
    if refinement == "error":
        witness = HIGH - 1 if provided < HIGH else HIGH
        probes["concrete-overflow-disagreement"] = (
            conjunction([*path, disagreement, f"(= {N} {witness})", f"(= {ERROR} 1)"]), "sat")
    return probes


def observe(client, name, case, scratch, files, z3):
    """Bind exact confirmation and publication status to the emitted source and SMT queries."""
    public, provided, body, refinement = case
    changed = add_workspace(client, name, public, provided)
    ids = changed["identities"]
    scope = SUPPORT["scope"](changed)
    verified = client.call("verify_workspace", scope)
    report = verified["report"]["report"]
    binding = {"implementation_hash": ids["f"], "required_or_public_contract_hash": ids["public"],
               "provided_contract_hash": ids["provided"]}
    alias, = (alias for alias, identity in report["identities"].items() if identity == binding)
    check, = (entry for entry in report["checks"] if entry["function"] == alias)
    assert (check["body"], check["refinement"]) == (body, refinement), (name, check)
    accepted = body == refinement == "verified"
    expected_kinds = [] if accepted else ["body-postcondition" if body == "error" else "provider-guarantee"]
    failures = sorted({failure["kind"] for failure in verified["failures"]})
    assert failures == expected_kinds and report["status"] == ("VERIFIED" if accepted else "REJECTED"), (name, report)
    observed_witnesses = {role: check.get(role + "_counterexamples", []) for role in ("body", "refinement")}
    overflow = {"error": OVERFLOW, "value": None}
    expected_witnesses = {"body": [], "refinement": []}
    if body == "error":
        expected_witnesses["body"].append({"arguments": {"n": HIGH}, "kind": "body-postcondition",
                                           "observed_outcome": overflow, "status": "confirmed-source"})
    if refinement == "error":
        widened = provided < HIGH
        expected_witnesses["refinement"].append({
            "arguments": {"n": HIGH - 1 if widened else HIGH}, "kind": "provider-guarantee",
            "model_outcome": overflow, "observed_outcome": {"error": None, "value": HIGH} if widened else overflow,
            "status": "confirmed-contract" if widened else "confirmed-source",
        })
    assert observed_witnesses == expected_witnesses, (name, observed_witnesses)
    subject = report["boogie_source_sha256"]
    source = (scratch / f"{subject}.bpl").read_bytes()
    assert digest(source) == subject and b"result_error := 1;" in source
    (files / f"{name}.bpl").write_bytes(source)
    clauses = SUPPORT["extract"](source.decode(), check)
    query = files / f"{name}.smt2"
    results = SUPPORT["solve"](z3, probes_for(clauses, public, provided, refinement), query)
    publication = client.call("commit_workspace", scope, succeeds=accepted)
    if accepted:
        bindings = json.loads((Path(publication["package_path"]) / "bindings.json").read_text())
        bound, = (row for row in bindings if row["interfaceHash"] == ids["api"])
        assert bound["implHash"] == ids["f"]
    else:
        assert publication["code"] == "VerificationFailed"
    return {"ids": ids, "binding_alias": alias, "body": body, "refinement": refinement, "failed_kinds": failures,
            "report_status": report["status"], "published": accepted, "counterexamples": observed_witnesses,
            "boogie_sha256": subject, "smt2_sha256": digest(query.read_bytes()), "z3_checks": results}


def main():
    """Capture actual Toolchain outcomes, exact generated files and independent comparisons."""
    args = argparse.ArgumentParser(description=__doc__)
    for key in ("server", "boogie", "z3"):
        args.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    args.add_argument("output", type=Path)
    options = args.parse_args()
    options.output.mkdir()
    with TemporaryDirectory(prefix="llmlang-i64-overflow-refinement-") as folder:
        scratch = Path(folder)
        env = {"BOOGIE": str(SUPPORT["WRAPPER"]), "LLMLANG_REAL_BOOGIE": str(options.boogie),
               "Z3": str(options.z3), "LLMLANG_BPL_CAPTURE": folder}
        try:
            with patch.dict(os.environ, env), SUPPORT["server"](options.server, scratch / "server") as client:
                results = {name: observe(client, name, case, scratch, options.output, options.z3)
                           for name, case in CASES.items()}
        finally:
            SUPPORT["shutdown_suite_daemons"]()
    print(json.dumps({"python": platform.python_version(), "server_revision": SUPPORT["PIN"], "language_version": "2.5.8.1.1",
                      "tools_sha256": {key: digest(getattr(options, key).read_bytes()) for key in ("server", "boogie", "z3")},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes())
                                         for path in (Path(__file__), FIXTURE, SUPPORT["WRAPPER"])},
                      "observations": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
