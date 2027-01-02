"""Replay actual production F64 SMT queries against a finite bit-pattern oracle."""

import argparse
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

POS_ZERO = 0
NEG_ZERO = 0x8000000000000000
FINITE = (POS_ZERO, NEG_ZERO, 1, 0x000FFFFFFFFFFFFF, 0x3FF0000000000000, 0x7FEFFFFFFFFFFFFF)
SPECIAL = (0x7FF0000000000000, 0xFFF0000000000000, 0x7FF8000000000001)
REPRESENTED = FINITE + SPECIAL
CHECK_INPUTS = REPRESENTED + (0x8000000000000001,)
RULES = {"exact": "exact(result, value)", "finite": "is_finite(result)", "bits": "bits(result) == bits(value)"}
CASES = {
    "finite_exact": (FINITE, FINITE, "exact", "exact", False),
    "exact_implies_finite": (FINITE, FINITE, "exact", "finite", False),
    "narrowed_domain": ((POS_ZERO,), FINITE, "exact", "exact", False),
    "finite_not_exact": (FINITE, FINITE, "finite", "exact", False),
    "collapsed_zero_sign": ((POS_ZERO, NEG_ZERO), (POS_ZERO, NEG_ZERO), "exact", "exact", True),
    "nonfinite_exact": (REPRESENTED, REPRESENTED, "exact", "exact", False),
    "all_bits_preserved": (REPRESENTED, REPRESENTED, "bits", "bits", False),
}


def word(bits):
    """Present one exact binary64 representation in source and evidence."""
    return f"0x{bits:016x}"


def rule(kind, value, result):
    """Evaluate the declared predicate using unsigned words and the IEEE exponent."""
    finite = (result >> 52) & 0x7FF != 0x7FF
    return {"bits": value == result, "exact": finite and value == result, "finite": finite}[kind]


def domain(words):
    """Make the source contract admit only the enumerated input words."""
    return " or ".join(f"(bits(value) == {word(bits)})" for bits in words)


def solver_transcript(path):
    """Retain every check's exact assertions with a fixed wall-clock timeout."""
    raw = path.read_text()
    assert raw.startswith('(get-info :version)\n')
    pieces = re.findall(r'^\(reset\)\n.*?^\(check-sat\)\n', raw, re.M | re.S)
    assert len(pieces) == len(re.findall(r'^\(check-sat(?:-using)?\b', raw, re.M))
    return [re.sub(r'^\(set-option :timeout [0-9]+\)$', '(set-option :timeout 10000)', part, flags=re.M)
            for part in pieces]


def author(client, name, provided, public, p_rule, u_rule, constant_zero):
    """Bind an exact F64 implementation and public contract, for the published interface."""
    body = "{ 0.0f64 }" if constant_zero else "{ value }"
    work = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for contract_id, values, guarantee in (("provided", provided, p_rule), ("public", public, u_rule)):
        operations.append({"op": "put_contract", "id": contract_id, "rules": [
            {"kind": "requires", "predicate": domain(values)},
            {"kind": "ensures", "predicate": RULES[guarantee]},
        ]})
    operations.extend([
        {"op": "put_function", "id": "provider", "signature": "(value: F64) -> F64",
         "canonical_body": body, "provided_contract": local("provided"), "arch": "x86_64"},
        {"op": "put_interface", "id": "api", "name": f"{name}.api", "public_contract": local("public")},
        {"op": "bind", "interface": local("api"), "implementation": local("provider"), "arch": "x86_64",
         "expected_implementation": None},
    ])
    return client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], "bind", operations))


def record(client, work):
    """Verify both exact subjects through the ordinary Toolchain."""
    report = client.call("verify_workspace", scope(work))["report"]["report"]
    rows = {row["kind"]: row for row in report["floating_checks"]}
    assert set(rows) == {"body_conformance", "public_refinement"}, rows
    for row in rows.values():
        assert row["implementation_hash"] == work["identities"]["provider"], row
    assert rows["body_conformance"]["contract_hash"] == work["identities"]["provided"]
    for field, identifier in (("contract_hash", "public"), ("provided_contract_hash", "provided"),
                              ("interface_hash", "api")):
        assert rows["public_refinement"][field] == work["identities"][identifier], rows
    return rows


def smt(source, value=None, result=None):
    """Constrain the actual rendered declaration without rewriting its assertions."""
    pins = [f"(assert (= {name} #x{bits:016x}))\n" for name, bits in (("v0", value), ("v1", result))
            if bits is not None]
    for name, bits in (("v0", value), ("v1", result)):
        if bits is not None:
            assert any(f"({op} {name} {args}(_ BitVec 64)" in source for op, args in
                       (("declare-const", ""), ("define-fun", "() "))), (name, source)
    return source.removesuffix("(check-sat)\n") + "".join(pins) + "(check-sat)\n"


def probe(z3, query, words, oracle):
    """Check every concrete assignment and the unpinned query in fresh Z3."""
    expected = [oracle(*args) for args in words]
    source = query + "".join(smt(query, *args) for args in words)
    result = subprocess.run([z3, "-in", "-smt2"], input=source, text=True, capture_output=True, check=True)
    verdicts = result.stdout.splitlines()
    assert not result.stderr and verdicts == ["sat" if x else "unsat" for x in [any(expected), *expected]], (
        words, expected, verdicts, result.stderr)
    return {"unbound": verdicts[0], "concrete_checks": len(expected),
            "satisfiable_words": [[word(bits) for bits in args] for args, status in zip(words, expected) if status]}


def complete(z3, query, expected):
    """Replay a Boolean projection independently before considering its refinement fallback."""
    result = subprocess.run([z3, "-in", "-smt2"], input=query, text=True, capture_output=True, check=True)
    verdict = result.stdout.strip()
    assert not result.stderr and verdict == expected, (expected, result)
    return verdict


def compare(z3, pieces, rows, args):
    """Map query roles from the pinned provider verifier and test their meaning."""
    provided, public, p_rule, u_rule, constant_zero = args
    def bits_after_body(value):
        """Interpret the exact identity or constant source fixture."""
        return POS_ZERO if constant_zero else value

    counterexamples = {
        "body-postcondition": lambda value, result: value in provided and result == bits_after_body(value)
        and not rule(p_rule, value, result),
        "provider-precondition": lambda value, result: value in public and value not in provided,
        "provider-guarantee": lambda value, result: value in public and rule(p_rule, value, result)
        and not rule(u_rule, value, result),
    }
    checks = {}
    cursor = iter(pieces)

    def inputs(label, predicate):
        """Replay the next input-only query across the reference input words."""
        checks[label] = probe(z3, next(cursor), [(value,) for value in CHECK_INPUTS], predicate)

    inputs("body_domain", lambda value: value in provided)
    inputs("body_postcondition", lambda value: counterexamples["body-postcondition"](value, bits_after_body(value)))
    inputs("provider_domain", lambda value: value in provided)
    if provided != public or p_rule != u_rule:
        inputs("public_domain", lambda value: value in public)
    inputs("provider_precondition", lambda value: counterexamples["provider-precondition"](value, None))
    if checks["provider_precondition"]["unbound"] == "unsat":
        projected = next(cursor)
        checks["provider_guarantee_projection"] = complete(z3, projected, "sat" if p_rule == "finite" else "unsat")
        if checks["provider_guarantee_projection"] == "sat":
            checks["provider_guarantee"] = probe(z3, next(cursor), list(product(CHECK_INPUTS, CHECK_INPUTS)),
                                                counterexamples["provider-guarantee"])
    assert next(cursor, None) is None, pieces

    for role, labels in (("body_conformance", ("body_postcondition",)),
                         ("public_refinement", ("provider_precondition", "provider_guarantee"))):
        row = rows[role]
        failures = [label.replace("_", "-") for label in labels if checks.get(label, {}).get("unbound") == "sat"]
        assert row["status"] == ("REJECTED" if failures else "VERIFIED"), (checks, row)
        if failures:
            assert [row["failed"]] == failures
            model = row["counterexample"]
            args = [int(model[name]["bits"], 16) if name in model else None for name in ("value", "result")]
            assert counterexamples[failures[0]](*args), (model, failures)
    return checks


def publication(client, work, expected_identity):
    """Check the native ABI availability separately from the proof result."""
    identities = work["identities"]
    assert identities["provider"] == expected_identity
    result = client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], "test-export", [
        {"op": "put_export", "interface": identities["api"],
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_f64_probe"}},
    ]), succeeds=False)
    assert result["code"] == "ValidationFailed" and "no supported C export representation" in result["message"]
    published = client.call("commit_workspace", scope(work))
    binding, = json.loads((Path(published["package_path"]) / "bindings.json").read_text())
    assert binding["implHash"] == expected_identity and binding["interfaceHash"] == identities["api"]
    return {"c_abi_result": result, "binding": binding}


def main():
    """Run each capture in isolated state and emit exact file and tool identities."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda s: Path(s).resolve(strict=True))
    parser.add_argument("z3", type=lambda s: Path(s).resolve(strict=True))
    parser.add_argument("captured", type=Path)
    args = parser.parse_args()
    args.captured.mkdir(parents=True, exist_ok=True)
    cases = {}
    with TemporaryDirectory(prefix="llmlang-f64-source-") as work:
        scratch = Path(work)
        wrapper = scratch / "capture-z3"
        wrapper.write_text(f'#!/bin/sh\ntee "$LLMLANG_F64_CAPTURE" | {shlex.quote(str(args.z3))} "$@"\n')
        wrapper.chmod(0o755)
        for name, case in CASES.items():
            trace = scratch / name
            try:
                with patch.dict(os.environ, {"Z3": str(wrapper), "LLMLANG_F64_CAPTURE": str(trace)}):
                    with server(args.server, scratch / f"{name}-daemon") as client:
                        rows = record(client, author(client, name, *case))
            finally:
                shutdown_suite_daemons()
            pieces = solver_transcript(trace)
            output = args.captured / f"{name}.smt2"
            output.write_text("".join(pieces))
            cases[name] = {"capture": {"path": output.name, "sha256": sha256(output.read_bytes()).hexdigest()},
                           "queries": compare(args.z3, pieces, rows, case), "checks": rows}
        try:
            with patch.dict(os.environ, {"Z3": str(args.z3)}), server(args.server, scratch / "native-daemon") as client:
                for name, case in CASES.items():
                    rows = cases[name]["checks"]
                    work = author(client, name, *case)
                    if all(row["status"] == "VERIFIED" for row in rows.values()):
                        cases[name]["publication"] = publication(client, work,
                                                                 rows["body_conformance"]["implementation_hash"])
                    else:
                        refused = client.call("commit_workspace", scope(work), succeeds=False)
                        assert refused["code"] == "VerificationFailed"
                        cases[name]["publication"] = {"code": refused["code"]}
        finally:
            shutdown_suite_daemons()

    print(json.dumps({
        "tools": {"python": platform.python_version(), "architecture": platform.machine(),
                  "z3_version": subprocess.check_output([args.z3, "-version"], text=True).strip()},
        "binary_sha256": {label: sha256(path.read_bytes()).hexdigest()
                          for label, path in (("llmlang-server", args.server), ("z3", args.z3))},
        "source_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest()
                          for path in (Path(__file__), ROOT / "draft/src/server/floating_terms.rs",
                                       ROOT / "draft/src/server/floating_native.rs", ROOT / "draft/src/server/z3_solver.rs",
                                       ROOT / "draft/build/server/tests/mcp_e2e.py")},
        "probe_inputs": [word(bits) for bits in CHECK_INPUTS],
        "cases": cases,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
