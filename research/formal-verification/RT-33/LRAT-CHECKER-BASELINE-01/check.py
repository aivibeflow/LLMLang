"""Qualify strict LRAT closure with established CaDiCaL and the verified Lean checker."""

import argparse
from hashlib import sha256
from itertools import product
import json
from os import environ
from pathlib import Path
import platform
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PIN = "60a6bf617c5361d25215c159eb8faba1c9ecc150"
FORMULAS = {
    "unit": (1, [(1,), (-1,)]),
    "four": (2, [(1, 2), (-1, 2), (1, -2), (-1, -2)]),
    "implication": (3, [(1,), (-1, 2), (-2, 3), (-3,)]),
    "sat": (2, [(1, 2), (-1, 2), (1, -2)]),
    "swapped": (1, [(1,), (1,)]),
}


def sha(raw):
    """Identify exact CNF, certificate, generated proof, and tool bytes."""
    return sha256(raw).hexdigest()


def dimacs(bound, clauses):
    """Write the conservative DIMACS subset used by all selected fixtures."""
    lines = [f"p cnf {bound} {len(clauses)}"]
    for row in clauses:
        assert all(0 < abs(value) <= bound for value in row)
        lines.append(" ".join(map(str, (*row, 0))))
    return "\n".join(lines) + "\n"


def oracle(bound, clauses):
    """Label a small fixed fixture by explicit truth-table enumeration."""
    return [tuple(bits) for bits in product((False, True), repeat=bound)
            if all(any(bits[abs(index) - 1] == (index > 0) for index in row) for row in clauses)]


def actions(text):
    """Decode the generated proof independently for the kernel's explicit action argument."""
    terms = []
    for row in text.splitlines():
        tokens = row.split()
        if tokens[1] == "d":
            ids = tuple(map(int, tokens[2:-1]))
            assert tokens[-1] == "0" and ids and all(identity > 0 for identity in ids)
            terms.append(".del #[" + ", ".join(map(str, ids)) + "]")
            continue
        fields = list(map(int, tokens))
        identity, *rest = fields
        stop = rest.index(0)
        clause, hints = rest[:stop], rest[stop + 1:-1]
        assert rest[-1] == 0 and hints and all(hint > 0 for hint in hints)
        hint_list = "#[" + ", ".join(map(str, hints)) + "]"
        if clause:
            literal_list = "#[" + ", ".join(map(str, clause)) + "]"
            terms.append(f".addRup {identity} {literal_list} {hint_list}")
        else:
            terms.append(f".addEmpty {identity} {hint_list}")
    return "#[" + ", ".join(terms) + "]"


def positive_exports(cadical, directory):
    """Generate certificates only for the predeclared small propositional fixtures."""
    tests, proofs = {}, {}
    for label, (bound, clauses) in FORMULAS.items():
        problem = directory / f"{label}.cnf"
        proof = directory / f"{label}.lrat"
        problem.write_text(dimacs(bound, clauses))
        inputs = oracle(bound, clauses)
        record = {"cnf": problem.read_text(), "cnf_sha256": sha(problem.read_bytes()),
                  "truth_table_size": 2 ** bound, "sat_assignments": inputs}
        tests[label] = record
        if label == "swapped":
            continue
        run = subprocess.run([str(cadical), "--lrat", "--no-binary", str(problem), str(proof)],
                             capture_output=True, text=True, timeout=15)
        status = "SATISFIABLE" if inputs else "UNSATISFIABLE"
        assert f"s {status}" in run.stdout and run.returncode == (10 if inputs else 20)
        record.update(solver_status=status, solver_exit=run.returncode)
        if inputs:
            assert not proof.exists() or not proof.read_bytes()
        else:
            proofs[label] = proof.read_text()
            record["certificate"] = proofs[label]
            record["certificate_sha256"] = sha(proof.read_bytes())
    return tests, proofs


def proof_source(certificates):
    """Produce independent kernel truth tables and exact parser-equivalence checks."""
    source = ["import Strict", "open Std.Sat Std.Tactic.BVDecide StrictLRATBaseline"]
    for name, (_, clauses) in FORMULAS.items():
        rendered = [
            "clause [" + ", ".join(f"({abs(item)-1}, {str(item > 0).lower()})" for item in row) + "]"
            for row in clauses
        ]
        source.append(f"def formula_{name} : CNF Nat := ⟨#[" + ", ".join(rendered) + "]⟩")
    for name, proof in certificates.items():
        bound, _ = FORMULAS[name]
        source += [
            f"def actions_{name} : Array LRAT.IntAction := {actions(proof)}",
            f"theorem checked_{name} : formula_{name}.Unsat := by",
            "  intro assignment",
            "  " + " <;> ".join(f"cases h{i} : assignment {i}" for i in range(bound)) + " <;>",
            f"    simp [formula_{name}, CNF.eval, CNF.Clause.eval, clause, " +
            ", ".join(f"h{i}" for i in range(bound)) + "]",
            f"#print axioms checked_{name}",
        ]
    unit = certificates["unit"]
    fields = unit.strip().split()
    assert len(fields) == 5 and fields[1] == fields[-1] == "0"
    index = int(fields[0])
    negatives = {
        "swapped_formula": ("swapped", unit, "checker-refused"),
        "wrong_hints": ("unit", f"{index} 0 1 1 0\n", "checker-refused"),
        "out_of_scope_hint": ("unit", f"{index} 0 1 99 0\n", "action-profile-refused"),
        "nonsequential_addition": ("unit", f"{index + 2} 0 1 2 0\n", "action-profile-refused"),
        "missing_empty_ending": ("four", "\n".join(certificates["four"].splitlines()[:-1]) + "\n",
                                 "action-profile-refused"),
        "extra_step_after_close": ("unit", unit + f"{index + 1} 0 1 2 0\n", "action-profile-refused"),
        "deleted_hint": ("unit", f"{index} d 1 0\n" + unit, "action-profile-refused"),
        "malformed_terminator": ("unit", " ".join(fields[:-1]) + "\n", "malformed"),
        "oversize_text": ("unit", unit * 2000, "text-profile-refused"),
    }
    source.append("def main : IO Unit := do")
    for name, proof in certificates.items():
        value = json.dumps(proof)
        bound, _ = FORMULAS[name]
        source += [
            f"  let certificate_{name} := ({value} : String).toUTF8",
            f"  match LRAT.parseLRATProof certificate_{name} with",
            f"  | .ok parsed => unless parsed == actions_{name} do throw (IO.userError \"parser differs on {name}\")",
            f"  | .error _ => throw (IO.userError \"parser rejected {name}\")",
            f"  IO.println s!\"{name},{{classifyText {bound} formula_{name} certificate_{name}}}\"",
        ]
    for name, (formula, proof, _) in negatives.items():
        value = json.dumps(proof) if name != "oversize_text" else f"String.join (List.replicate 2000 {json.dumps(unit)})"
        bound = FORMULAS[formula][0]
        source += [
            f"  let negative_{name} := ({value} : String).toUTF8",
            f"  IO.println s!\"{name},{{classifyText {bound} formula_{formula} negative_{name}}}\"",
        ]
    return "\n".join(source) + "\n", negatives


def tool_provenance(lean, cadical):
    """Pin versions and the upstream proof checker and parser sources used by this replay."""
    root = lean.parent.parent / "src/lean/Std/Tactic/BVDecide/LRAT"
    files = ("Checker.lean", "Parser.lean", "Internal/Checker.lean", "Internal/Rup.lean")
    lean_version = subprocess.check_output([str(lean), "--version"], text=True).strip()
    cadical_version = subprocess.check_output([str(cadical), "--version"], text=True).strip()
    assert "version 4.36.0," in lean_version and cadical_version == "2.1.2"
    return {"lean": {"version": lean_version, "sha256": sha(lean.read_bytes())},
            "cadical": {"version": cadical_version, "sha256": sha(cadical.read_bytes())},
            "library_source_sha256": {name: sha((root / name).read_bytes()) for name in files}}


def assert_axioms(line, theorem):
    """Reject warnings, theorem mismatches, and axioms outside the standard Lean basis."""
    assert line.startswith(f"'{theorem}'"), line
    _, _, values = line.partition("[")
    if values:
        assert set(values.rstrip("]").split(", ")) <= {"propext", "Quot.sound", "Classical.choice"}, line


def main():
    """Run separate truth-table, external certificate generation, and kernel checks."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("lean", "cadical"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    provenance = tool_provenance(args.lean, args.cadical)
    with TemporaryDirectory(prefix="llmlang-lrat-check-") as temporary:
        work = Path(temporary)
        inputs, proofs = positive_exports(args.cadical, work)
        theory, negatives = proof_source(proofs)
        shutil.copyfile(HERE / "Strict.lean", work / "Strict.lean")
        policy = subprocess.run([str(args.lean), "-DwarningAsError=true", "-o", "Strict.olean", "Strict.lean"], cwd=work,
                                capture_output=True, text=True, timeout=40)
        assert policy.returncode == 0 and not policy.stderr, policy.stdout + policy.stderr
        policy_axioms = policy.stdout.strip()
        assert_axioms(policy_axioms, "StrictLRATBaseline.checkActions_sound")
        (work / "Fixtures.lean").write_text(theory)
        compiled = subprocess.run([str(args.lean), "-DwarningAsError=true", "--run", "Fixtures.lean"], cwd=work,
                                  env=environ | {"LEAN_PATH": str(work)}, capture_output=True, text=True, timeout=50)
        assert compiled.returncode == 0 and not compiled.stderr, compiled.stdout + compiled.stderr
        lines = compiled.stdout.splitlines()
    axioms = lines[:len(proofs)]
    for label, line in zip(proofs, axioms, strict=True):
        assert_axioms(line, f"checked_{label}")
    observed = dict(line.split(",") for line in lines[len(proofs):])
    expected = dict.fromkeys(proofs, "checked") | {name: record[2] for name, record in negatives.items()}
    assert observed == expected
    print(json.dumps({
        "source_revision": PIN, "python": platform.python_version(), "provenance": provenance,
        "strict_policy_sha256": sha((HERE / "Strict.lean").read_bytes()),
        "kernel_axioms": [policy_axioms, *axioms],
        "kernel_fixture_method": "case split over declared truth-table variables",
        "positive_inputs": inputs, "generated_lean_sha256": sha(theory.encode()), "generated_lean": theory,
        "negative_inputs": {name: {"formula": target, "proof_sha256": sha(proof.encode()),
                                    "proof_bytes": len(proof.encode()), "observed": observed[name]}
                            for name, (target, proof, _) in negatives.items()},
        "runtime_positive_checks": {name: observed[name] for name in proofs},
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
