"""Rebuild the historical checker and verify the wrapper guard lemmas."""

import argparse
import json
from pathlib import Path
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASELINE = "9048fc90632ccc58660bcb3f3eebf4dd26ed01c6"
AXIOMS = {
    "actionGuards": "[propext]",
    "proofGuards": "[propext, Classical.choice, Quot.sound]",
    "formulaGuards": "[propext, Classical.choice, Quot.sound]",
    "acceptedPair": "[propext, Classical.choice, Quot.sound]",
    "satisfiableUnitRefused": "[propext, Classical.choice, Quot.sound]",
}


def main():
    """Identify the checked sources, kernel executable and axiom reports."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("scratch", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    replay = runpy.run_path(HERE.parent / "LRAT-RESOURCE-BOUNDARIES-01/check.py")
    digest = replay["sha"]
    execute = replay["execute"]
    source_ids = {}
    with TemporaryDirectory(prefix="lrat-guard-lemmas-", dir=args.scratch) as directory:
        work = Path(directory)
        for module, relative in replay["MODULES"].items():
            path = f"{replay['RT']}/{relative}"
            source = subprocess.check_output(["git", "show", f"{BASELINE}:{path}"], cwd=ROOT)
            source_ids[path] = digest(source)
            local = f"{module}.lean"
            (work / local).write_bytes(source)
            execute(args.lean, work, "-o", f"{module}.olean", local)
        guards = (HERE / "Guards.lean").read_bytes()
        (work / "Guards.lean").write_bytes(guards)
        result = execute(args.lean, work, "Guards.lean").splitlines()
    expected = [
        f"'LRATGuardEvidence.{name}' depends on axioms: {axioms}"
        for name, axioms in AXIOMS.items()
    ]
    if result != expected:
        raise ValueError(f"Unexpected Lean declarations or axiom report: {result}")
    receipt = {
        "baseline": BASELINE,
        "lean": subprocess.check_output([args.lean, "--version"], text=True).strip(),
        "lean_sha256": digest(args.lean.read_bytes()),
        "pinned_lean_inputs_sha256": source_ids,
        "guard_lemmas_sha256": digest(guards),
        "axioms": result,
    }
    print(json.dumps(receipt, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
