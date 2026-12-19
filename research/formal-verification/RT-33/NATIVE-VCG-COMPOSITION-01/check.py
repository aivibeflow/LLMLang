"""Check exact emitted guard artifacts against the complete Lean scalar path model."""

import argparse
from dataclasses import asdict
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent
MODEL = RT / "NATIVE-VCG-PATHS-01/Paths.lean"
VIR = RT / "NATIVE-VIR-SPG-01"
DIRECT = RT / "NATIVE-VCG-DIRECT-SMT-01"
CHECK = RT / "NATIVE-VCG-INDEPENDENT-01"
PIN = "3ddc4a049178ab61dd83bb6ddde51e868a0be805"


def sha(data):
    """Identify source files and exact generated proof source."""
    return sha256(data).hexdigest()


def pinned(path):
    """Reject working-tree drift in every reused source or evidence artifact."""
    archived = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert archived == path.read_bytes(), path
    return archived


def proof_for(vir, direct, independent, packets, wire_cases):
    """Join exact emitted guards and candidate terms in a checked observation statement."""
    source = [
        "import Paths", "open NativeVCGPaths", "set_option maxHeartbeats 4000000",
        "def observed (paths : List (Bool × Result)) : List Result :=",
        "  (paths.filter Prod.fst).map Prod.snd",
        "theorem signed_low_literal : lower = (-9223372036854775808 : Int) := by decide",
        "theorem signed_high_literal : upper = (9223372036854775807 : Int) := by decide",
    ]
    records = {}
    for name, subject in packets["subjects"].items():
        if name == "division":
            assert subject["candidate_status"] == "UNSUPPORTED"
            continue
        ast = subject["binding"]["program"]
        term = vir["to_lean"](ast)
        assert f"theorem generated_{name} : {term} =" in packets["proofs"]["generated_lean"]
        guard_terms = []
        outcomes = []
        artifacts = []
        for index, path in enumerate(direct["paths"](ast)):
            case = wire_cases[f"{name}.path-{index}"]
            query, wire = case["typed_query"], case["wire_smt2"]
            assert sha(wire.encode()) == case["wire_sha256"] and query["subject"] == subject["identity"]
            assert query["question"] == "path feasibility"
            assert (query["lower"], query["upper"]) == (direct["LOW"], direct["HIGH"])
            normalized_guard = json.loads(json.dumps(asdict(path.guard)))
            assert query["formula"] == normalized_guard
            _, guard = independent["validate_binding"](wire, query["formula"], query["lower"], query["upper"])
            guard_terms.append(independent["lean_term"](guard))
            if path.value is None:
                outcome = ".overflow"
            else:
                outcome = ".returned (" + independent["lean_term"](json.loads(json.dumps(asdict(path.value)))) + ")"
            outcomes.append(outcome)
            artifacts.append({"case": f"{name}.path-{index}", "wire_sha256": case["wire_sha256"],
                              "guard": guard, "signed_value": asdict(path.value) if path.value is not None else None})
        emitted = [f"(decide ({guard}), {outcome})" for guard, outcome in zip(guard_terms, outcomes, strict=True)]
        source += [
            f"def program_{name} : Program := {term}",
            f"def emitted_{name} (n : Int) : List (Bool × Result) := [" + ", ".join(emitted) + "]",
            f"theorem emitted_{name}_composes (n cell : Int) :",
            f"    observed (emitted_{name} n) = (selected (generate program_{name}) ⟨n, cell⟩).map Observation.result := by",
            "  rw [exact_paths]",
            "  by_cases hFit : -9223372036854775808 ≤ n + 1 ∧ n + 1 ≤ 9223372036854775807 <;>",
        ]
        if name == "saturating":
            source.append("  by_cases hBranch : n = 9223372036854775807 <;>")
        elif name == "guarded":
            source.append("  by_cases hBranch : n < 0 <;>")
        extra = ", hBranch" if name != "increment" else ""
        branch_definition = "holds, " if name != "increment" else ""
        source += [
            f"  simp [observed, emitted_{name}, program_{name}, execute, {branch_definition}eval, readOperand, readSlot,",
            f"    assignValue, fits, signed_low_literal, signed_high_literal, hFit{extra}]",
            f"#print axioms emitted_{name}_composes",
        ]
        records[name] = {"source_identity": subject["identity"], "emitted_guard_artifacts": artifacts}

    # A dropped error guard cannot satisfy the same exact projected result at the endpoint.
    source += [
        "theorem missing_overflow_disagrees (cell : Int) :",
        "    observed ((emitted_increment upper).take 1) ≠",
        "      (selected (generate program_increment) ⟨upper, cell⟩).map Observation.result := by",
        "  rw [← emitted_increment_composes]",
        "  decide",
        "#print axioms missing_overflow_disagrees",
    ]
    return "\n".join(source) + "\n", records


def main():
    """Kernel-check the linked proofs and archive every exact input identity."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("lean", type=lambda path: Path(path).resolve(strict=True))
    args = cli.parse_args()
    paths = (MODEL, MODEL.parent / "evidence.json", VIR / "check.py", VIR / "evidence.json",
             DIRECT / "check.py", DIRECT / "evidence.json", CHECK / "check.py", CHECK / "evidence.json")
    locked = {path: pinned(path) for path in paths}
    vir = runpy.run_path(str(VIR / "check.py"))
    direct = runpy.run_path(str(DIRECT / "check.py"))
    independent = runpy.run_path(str(CHECK / "check.py"))
    model_data = json.loads(locked[MODEL.parent / "evidence.json"])
    assert sha(args.lean.read_bytes()) == model_data["lean_sha256"]
    vir_data = json.loads(locked[VIR / "evidence.json"])
    assert vir_data["model_sha256"] == sha(locked[MODEL])
    direct_data = json.loads(locked[DIRECT / "evidence.json"])
    assert direct_data["typed_vir_receipt_sha256"] == sha(locked[VIR / "evidence.json"])
    assert json.loads(locked[CHECK / "evidence.json"])["direct_query_receipt_sha256"] == sha(locked[DIRECT / "evidence.json"])
    source, records = proof_for(vir, direct, independent, vir_data, direct_data["cases"])
    with TemporaryDirectory(prefix="llmlang-vcg-composition-") as temporary:
        folder = Path(temporary)
        shutil.copyfile(MODEL, folder / "Paths.lean")
        subprocess.run([str(args.lean), "-DwarningAsError=true", "-o", "Paths.olean", "Paths.lean"],
                       cwd=folder, capture_output=True, text=True, check=True, timeout=45)
        (folder / "Composition.lean").write_text(source)
        proof = subprocess.run([str(args.lean), "-DwarningAsError=true", "Composition.lean"],
                               cwd=folder, env=environ | {"LEAN_PATH": str(folder)},
                               capture_output=True, text=True, timeout=60)
        assert proof.returncode == 0 and not proof.stderr, proof.stdout + proof.stderr
    axioms = proof.stdout.splitlines()
    assert len(axioms) == 4 and "sorryAx" not in proof.stdout
    assert all(line.endswith("does not depend on any axioms") or (
        set(line.partition("[")[2].rstrip("]").split(", ")) <= {"propext", "Classical.choice", "Quot.sound"}) for line in axioms)
    print(json.dumps({
        "scope": "exact emitted guards and tagged outcomes for three scalar subjects",
        "source_revision": PIN, "python": platform.python_version(), "lean_sha256": sha(args.lean.read_bytes()),
        "inputs": {path.relative_to(ROOT).as_posix(): sha(data) for path, data in locked.items()},
        "subjects": records, "lean_proof": source, "lean_proof_sha256": sha(source.encode()), "axioms": axioms,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
