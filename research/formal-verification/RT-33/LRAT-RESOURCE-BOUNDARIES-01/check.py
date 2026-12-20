"""Replay exact size boundaries of the bounded DIMACS/LRAT wrapper."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = "research/formal-verification/RT-33"
PIN = "ed47c9fde55b0fa52cc119adaf37ef195a5fb6af"
MODULES = {
    "Ordered": "LLMLANG-LRAT-ORDERED-01/Ordered.lean",
    "Strict": "LRAT-CHECKER-BASELINE-01/Strict.lean",
    "Trace": "LLMLANG-LRAT-TRACE-01/Trace.lean",
    "Wire": "LLMLANG-LRAT-TRACE-01/Wire.lean",
    "Dimacs": "LLMLANG-LRAT-DIMACS-01/Dimacs.lean",
}


def sha(data):
    """Identify exact source, tool and test bytes."""
    return sha256(data).hexdigest()


def cnf(count):
    """Construct canonical one-variable rows beginning with contradictory units."""
    return f"p cnf 1 {count}\n1 0\n-1 0\n" + "1 0\n" * (count - 2)


def certificate(clauses, actions):
    """Repeat a justified unit addition before the empty-clause derivation."""
    additions = [f"{ident} 1 0 1 0\n" for ident in range(clauses + 1, clauses + actions)]
    return "".join(additions) + f"{clauses + actions} 0 1 2 0\n"


def fixtures():
    """Create one admitted and one over-limit case per measured guard."""
    base = certificate(2, 1)
    return {
        "clause32": (32, 1, cnf(32), certificate(32, 1), True),
        "clause33": (33, 1, cnf(33), certificate(33, 1), False),
        "action64": (2, 64, cnf(2), certificate(2, 64), True),
        "action65": (2, 65, cnf(2), certificate(2, 65), False),
        "proof4096": (2, 1, cnf(2), base + "c " + "x" * (4093 - len(base)) + "\n", True),
        "proof4097": (2, 1, cnf(2), base + "c " + "x" * (4094 - len(base)) + "\n", False),
    }


def standalone_truth(formula):
    """Evaluate both complete assignments independently of Lean."""
    header, *rows = formula.splitlines()
    assert header.split()[:3] == ["p", "cnf", "1"] and int(header.split()[3]) == len(rows)
    literals = [int(row.split()[0]) for row in rows]
    assert all(row.endswith(" 0") for row in rows) and set(literals) == {-1, 1}
    return [x for x in (False, True) if all(x == (lit > 0) for lit in literals)]


def harness(cases):
    """Measure parser, abstract trace and full wrapper separately."""
    source = [
        "import Dimacs", "open Std.Tactic.BVDecide LRATTrace LRATTraceWire",
        "def runCase (name formula proof : String) (initial : List Clause) : IO Unit := do",
        "  let bytes := proof.toUTF8",
        "  let parsed := LRAT.parseLRATProof bytes",
        "  let count := match parsed with | .ok actions => actions.size | .error _ => 0",
        "  let trace := match parsed with",
        "    | .error _ => false",
        "    | .ok actions => match actions.toList.mapM (decodeAction 1) with",
        "      | none => false",
        "      | some actions => checkTrace actions (initialState initial) initial.length",
        '  IO.println s!"{name},{bytes.size},{count},{trace},{(LRATDimacs.decode formula).isSome},{LRATDimacs.verify formula bytes}"',
        "def main : IO Unit := do",
    ]
    for name, (count, _, formula, proof, _) in cases.items():
        initial = "[2, 1" + ", 2" * (count - 2) + "]"
        source.append(f"  runCase {json.dumps(name)} {json.dumps(formula)} {json.dumps(proof)} {initial}")
    return "\n".join(source) + "\n"


def execute(lean, root, *command):
    """Use the pinned interpreter and fail closed on diagnostics."""
    result = subprocess.run([lean, "-DwarningAsError=true", *command], cwd=root,
                            env=os.environ | {"LEAN_PATH": str(root)}, check=True,
                            text=True, capture_output=True, timeout=120)
    assert not result.stderr
    return result.stdout


def main():
    """Compare the six exact cases to independently predicted dispositions."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("scratch", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    cases = fixtures()
    source = harness(cases)
    inputs = {}
    with TemporaryDirectory(prefix="lrat-boundaries-", dir=args.scratch) as directory:
        work = Path(directory)
        for module, path in MODULES.items():
            material = subprocess.check_output(["git", "show", f"{PIN}:{RT}/{path}"], cwd=ROOT)
            inputs[path] = sha(material)
            local = f"{module}.lean"
            (work / local).write_bytes(material)
            execute(args.lean, work, "-o", f"{module}.olean", local)
        (work / "Cases.lean").write_text(source)
        lines = execute(args.lean, work, "--run", "Cases.lean").splitlines()
    result = {}
    for line in lines:
        name, size, parsed, trace, decoded, verdict = line.split(",")
        clauses, actions, formula, proof, expected = cases[name]
        assert not standalone_truth(formula)
        assert int(size) == len(proof.encode()) and int(parsed) == actions
        assert trace == "true" and decoded == str(clauses <= 32).lower()
        assert verdict == str(expected).lower()
        result[name] = {"clauses": clauses, "actions": actions, "proof_bytes": int(size),
                        "trace_relation": trace == "true", "formula_decoded": decoded == "true",
                        "wrapper_accepts": verdict == "true", "formula": formula, "proof": proof}
    assert result.keys() == cases.keys()
    print(json.dumps({"baseline": PIN, "inputs": inputs, "harness_sha256": sha(source.encode()),
                      "lean": subprocess.check_output([args.lean, "--version"], text=True).strip(),
                      "lean_sha256": sha(args.lean.read_bytes()), "cases": result}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
