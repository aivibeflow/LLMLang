"""Check existing native certificate and external SAT routes on small public Boolean CNFs."""

import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BASELINE = PLAN["baseline"]
SERVER = "draft/src/server/"
REFERENCE = "research/formal-verification/RT-33/DPLL-TWO-BOOLEAN-01"
CONTROLS = {
    "empty": [],
    "empty_clause": [[]],
    "duplicate_literal_and_unit": [[1, 1], [1]],
    "tautology_and_opposing_units": [[1, -1], [2], [-2]],
    "one_room": [[1, 2, 3, 4], [-1, -2], [-1, -3], [-1, -4], [-2, -3], [-2, -4], [-3, -4]],
    "two_independent_choices": [[1, 2], [-1, -2], [3, 4], [-3, -4]],
    "missing_prerequisite": [[1], [-1, 2], [-2]],
    "unavailable_shared_room": [[1, 2], [-1, 3], [-2, 3], [-3]],
}


def sha(data):
    """Identify exact fixture, compiled and tool bytes."""
    return sha256(data).hexdigest()


def pin(checkout, path):
    """Require unchanged ordinary source at the named Git baseline."""
    declared = subprocess.check_output(["git", "-C", checkout, "show", f"{BASELINE}:{path}"], timeout=30)
    assert declared == (checkout / path).read_bytes()
    return declared


def subset_clauses(items):
    """Enumerate every subset in deterministic mask order."""
    for mask in range(1 << len(items)):
        yield [clause for ordinal, clause in enumerate(items) if mask & (1 << ordinal)]


def smt_literal(value):
    """Translate only exact Boolean symbols and signs."""
    return f"v{value - 1}" if value > 0 else f"(not v{-value - 1})"


def clause_text(clause):
    """Render one exact public disjunction, including its empty identity."""
    literals = [smt_literal(value) for value in clause]
    if not literals:
        return "false"
    if len(literals) == 1:
        return literals[0]
    return "(or " + " ".join(literals) + ")"


def query(name, variables, clauses):
    """Keep native certificate and external supervisor on identical query bytes."""
    names = [f"v{ordinal}" for ordinal in range(variables)]
    declarations = [f"(declare-const {variable} Bool)" for variable in names]
    assertions = [f"(assert {clause_text(clause)})" for clause in clauses] or ["(assert true)"]
    control = next(((number, index) for number in range(1 << variables)
                    for index, clause in enumerate(clauses)
                    if satisfied([clause], tuple(bool(number & (1 << bit)) for bit in range(variables)))), None)
    return {"id": name, "variables": names, "clauses": clauses,
            "wire": "\n".join(declarations + assertions), "in_range_control": control}


def cohort():
    """Create only the preregistered exact small general-purpose Boolean cases."""
    binary = [[literal for literal in (a, b) if literal] for a, b in product((0, -1, 1), (0, -2, 2))]
    ternary = [[sign * index for index, sign in enumerate(signs, 1)] for signs in product((-1, 1), repeat=3)]
    families = [query(f"two-{index:03}", 2, clauses) for index, clauses in enumerate(subset_clauses(binary))]
    families += [query(f"three-{index:03}", 3, clauses) for index, clauses in enumerate(subset_clauses(ternary))]
    families += [query(name, 4, clauses) for name, clauses in CONTROLS.items()]
    assert len(families) == len({item["id"] for item in families}) == 776
    return families


def satisfied(clauses, assignment):
    """Independently evaluate signed fixture clauses under a supplied assignment."""
    return all(any(assignment[abs(token) - 1] == (token > 0) for token in clause) for clause in clauses)


def models(clauses, count):
    """Calculate the exact complete finite truth table without invoking a solver."""
    return {row for row in product((False, True), repeat=count) if satisfied(clauses, row)}


def evidence(query_record, response):
    """Independently validate a complete model or each separately encoded refutation ordinal."""
    assert response["id"] == query_record["id"]
    clauses = query_record["clauses"]
    count = len(query_record["variables"])
    expected_model_set = models(clauses, count)
    external = response["ordinary_external"]
    native = response["native_certificate"]
    assert native["parse"] == "accepted"
    if expected_model_set:
        assert external["status"] == "SAT"
        assert all(isinstance(item, bool) for item in external["model"])
        assert tuple(external["model"]) in expected_model_set and native["certificate"] is None
        return "SAT"
    assert external["status"] == "UNSAT"
    assert native["verified"] and not native["bad_index"] and not native["truncated"]
    assert not native["old_key_on_same_semantics_new_wire"]
    control = query_record["in_range_control"]
    assert native["true_assertion_in_range"] is (None if control is None else False)
    certificate = native["certificate"]
    assert len(certificate) == 1 << count
    for valuation, ordinal in enumerate(certificate):
        convention = tuple(bool(valuation & (1 << bit)) for bit in range(count))
        assert ordinal < len(clauses) and not satisfied([clauses[ordinal]], convention)
    return "UNSAT"


def z3_script(z3, instructions):
    """Execute an ordinary tiny external solver session and preserve its exact replies."""
    completed = subprocess.run([z3, "-in", "-smt2"], input="\n".join(instructions) + "\n", text=True,
                               capture_output=True, timeout=15, check=True)
    assert not completed.stderr and "(error" not in completed.stdout
    return completed.stdout.splitlines()


def read_marked(lines, scope):
    """Separate result and optional Boolean assignment by an exact sentinel."""
    checks, out = [], []
    for line in lines:
        if line == "route-proof-end":
            checks.append(out)
            out = []
        else:
            out.append(line)
    assert not out and len(checks) == len(scope)
    for output, row in zip(checks, scope, strict=True):
        permitted = models(row["active"], 2)
        assert output[0] == ("sat" if permitted else "unsat")
        if permitted:
            model = dict(re.findall(r"\((v[01]) (true|false)\)", "".join(output[1:])))
            assert set(model) == {"v0", "v1"}
            assert tuple(model[f"v{ordinal}"] == "true" for ordinal in range(2)) in permitted
        else:
            assert output == ["unsat"]
    return checks


def incremental(z3):
    """Compare actual scoped external queries with explicit fresh assumptions."""
    config = ["(set-option :produce-models true)", "(declare-const v0 Bool)", "(declare-const v1 Bool)"]
    common = [[1, 2]]
    scripts = config + ["(assert (or v0 v1))"]
    steps = [
        ("base", [], [], []),
        ("assumption_conflict", [], [], [-1, -2]),
        ("outer", ["(push 1)", "(assert (not v0))"], [[-1]], []),
        ("nested_conflict", ["(push 1)", "(assert (not v1))"], [[-1], [-2]], []),
        ("pop_nested_assumption_conflict", ["(pop 1)"], [[-1]], [-2]),
        ("pop_outer_model", ["(pop 1)"], [], [-2]),
        ("base_after_pop", [], [], []),
    ]
    ledger = []
    for label, edit, frames, assumptions in steps:
        active = common + frames + [[literal] for literal in assumptions]
        enabled = models(active, 2)
        goal = "(check-sat-assuming (" + " ".join(map(smt_literal, assumptions)) + "))" if assumptions else "(check-sat)"
        model = ["(get-value (v0 v1))"] if enabled else []
        end = ['(echo "route-proof-end")']
        scripts.extend(edit + [goal] + model + end)
        fresh_script = config + [f"(assert {clause_text(clause)})" for clause in active] + ["(check-sat)"] + model + end
        ledger.append({"name": label, "active": active, "edit": edit, "assumptions": assumptions,
                       "fresh_wire": fresh_script, "fresh": z3_script(z3, fresh_script)})
    current = read_marked(z3_script(z3, scripts), ledger)
    for row, incremental_reply in zip(ledger, current, strict=True):
        fresh, = read_marked(row["fresh"], [row])
        row["incremental"] = incremental_reply
        assert incremental_reply[0] == fresh[0]
    return {"wire": scripts, "rows": ledger}


def compile_probe(args, scratch, receipts):
    """Compile the exact published modules with a research-only entry and telemetry hooks."""
    generated = {
        "ordinary_z3.rs": pin(args.checkout, SERVER + "z3_solver.rs"),
        "harness.rs": (HERE / "harness.rs").read_bytes(),
    }
    raw = pin(args.checkout, SERVER + "boolean_certificates.rs")
    constants = b'const FORMAT: &str = "llmlang-bool-enumeration/v1";\nconst MAX_VARIABLES: usize = 8;\nconst MAX_INPUT: usize = 8192;'
    assert all(line in raw and line in generated["harness.rs"] for line in constants.splitlines())
    generated["ordinary_kernel.rs"] = raw[raw.index(b"enum Term {"):raw.index(b"pub(super) fn replay(")]
    receipt_code = pin(args.checkout, SERVER + "proof_receipts.rs")
    generated["query_digest.rs"] = (b"use serde_json::Value;\nuse sha2::{Digest, Sha256};\n" +
        receipt_code[receipt_code.index(b"pub(super) fn digest("):receipt_code.index(b"pub(super) fn receipt_key(")])
    for name, payload in generated.items():
        (scratch / name).write_bytes(payload)
    dependency_paths = {key: getattr(args, key) for key in ("serde_json", "sha2", "rustix")}
    directories = sorted({str(path.parent) for path in dependency_paths.values()})
    dependency = [argument for directory in directories for argument in ("-L", f"dependency={directory}")]
    externs = [argument for key, path in dependency_paths.items() for argument in ("--extern", f"{key}={path}")]
    probe = scratch / "probe"
    subprocess.run([args.rustc, "--edition=2021", "-C", "debuginfo=0", "-C", "strip=symbols",
                    "--remap-path-prefix", f"{scratch}=/llmlang-boolean-boundary",
                    *dependency, *externs, scratch / "harness.rs", "-o", probe],
                   check=True, timeout=35)
    receipts["sections"] = {name: sha(payload) for name, payload in generated.items()}
    receipts["dependencies"] = {name: sha(path.read_bytes()) for name, path in dependency_paths.items()}
    receipts["binary"] = {"sha256": sha(probe.read_bytes()), "size": probe.stat().st_size}
    return probe


def replay(args, scratch, fixtures):
    """Check actual ordinary scope reset, bounded evidence and process interruption."""
    compile_receipt = {}
    probe = compile_probe(args, scratch, compile_receipt)
    delay = scratch / "delayed-solver"
    delay.write_bytes(f"#!{sys.executable}\n".encode() + (HERE / "delay.py").read_bytes())
    delay.chmod(0o700)
    marker = scratch / "received"
    env = {**os.environ, "LLMLANG_BOOLEAN_REAL_Z3": str(args.z3), "LLMLANG_BOOLEAN_DELAY_MARKER": str(marker)}
    actual = json.loads(subprocess.check_output([probe, args.z3, delay], input=json.dumps(fixtures).encode(),
                                               env=env, timeout=55))
    assert marker.read_bytes() == b"check received\n"
    counts = Counter(evidence(item, row) for item, row in zip(fixtures, actual["observations"], strict=True))
    assert actual["unsupported_nine_variables"] == {"parse": "unsupported"}
    unknown = {"status": "UNKNOWN", "reason": "verification time limit"}
    recovered = {"status": "SAT", "model": [True]}
    assert actual["interruption"] == {
        "expired": unknown, "expired_stopped": False, "recovered_same_process": recovered,
        "timed_out": unknown, "timed_out_stopped": True, "stopped_subsequent": unknown,
        "fresh_sat": recovered, "fresh_unsat": {"status": "UNSAT"},
    }
    return {"compile": compile_receipt, "native_and_ordinary": actual, "verdict_counts": counts,
            "in_range_false_refutations": sum(item["native_certificate"].get("true_assertion_in_range") is False
                                              for item in actual["observations"]),
            "interruption_marker": marker.read_text(), "incremental_external": incremental(args.z3)}


def main():
    """Bind tools and pinned files, replay the historic baseline and check the declared profile."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", "rustc", "z3", "serde_json", "sha2", "rustix"):
        parser.add_argument(key, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    paths = [f"{REFERENCE}/{name}" for name in ("check.py", "reference.py", "evidence.json")]
    paths += [SERVER + name for name in ("z3_solver.rs", "boolean_certificates.rs", "proof_receipts.rs")]
    pins = {path: sha(pin(args.checkout, path)) for path in paths}
    prior = subprocess.check_output([sys.executable, "-B", args.checkout / REFERENCE / "check.py"],
                                    cwd=args.checkout / REFERENCE, timeout=35)
    assert prior == pin(args.checkout, f"{REFERENCE}/evidence.json")
    fixtures = cohort()
    with TemporaryDirectory(prefix="llmlang-boolean-proof-") as directory:
        observation = replay(args, Path(directory), fixtures)
    tools = {name: sha(getattr(args, name).read_bytes()) for name in ("rustc", "z3")}
    print(json.dumps({"pins": pins, "tools": tools, "cohort_sha256": sha(json.dumps(fixtures).encode()),
                      "python": sys.version.split()[0],
                      "reference_sha256": sha(prior), **observation}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
