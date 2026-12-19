"""Adjudicate exact step-budget claims before reading the compared analyzer output."""

import argparse
from collections import Counter
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys


HERE = Path(__file__).resolve().parent
PILOT = HERE.parent / "INFERENCE-VECTORS-01"
SOURCE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
ROOT = HERE.parents[3]

# (case ID, independent conclusion, least witness if refuted).
# Derivations and the model-to-program boundary are in the accompanying report.
CLAIMS = (
    ("CXB-001-exact", "proved", None),
    ("CXB-001-too-low", "refuted", (1, 1, 0)),
    ("CXB-008-rectangle", "proved", None),
    ("CXB-008-linear-claim", "refuted", (2, 4, 2)),
    ("CXB-016-size-preserved", "proved", None),
    ("CXB-016-size-expanded", "refuted", (2, 6, 4)),
    ("CXB-022-missing", "unknown", None),
    ("CXB-022-conditional", "conditional", None),
    ("CXB-024-extra-work", "refuted", (2, 4, 2)),
    ("CXB-026-finite-parent", "unsupported", None),
    ("CXB-026-empty-parent", "unsupported", None),
    ("CXB-029-threshold", "refuted", (33, 161, 33)),
    ("CXB-029-bounded-domain", "unsupported", None),
    ("CXB-030-wrong-projection", "unsupported", None),
)


def sha256_file(path):
    """Hash the bytes bound into this report's replay receipt."""
    return sha256(path.read_bytes()).hexdigest()


def rerun_locked_pilot(lean):
    """Check the historical bytes before comparing the fresh analyzer results."""
    for name in ("run.py", "evidence.json"):
        path = PILOT / name
        expected = subprocess.check_output(
            ["git", "show", f"{SOURCE}:{path.relative_to(ROOT)}"], cwd=ROOT, timeout=30
        )
        if path.read_bytes() != expected:
            raise ValueError(f"Historical pilot input changed: {name}")
    actual = subprocess.check_output(
        [sys.executable, "-B", PILOT / "run.py"], cwd=ROOT, timeout=180,
        env={**os.environ, "LEAN": str(lean), "LC_ALL": "C", "PYTHONHASHSEED": "1"},
    )
    if actual != (PILOT / "evidence.json").read_bytes():
        raise ValueError("Historical pilot did not reproduce byte for byte")
    return json.loads(actual)


def compare(pilot):
    """Use independently authored labels instead of the pilot's expected field."""
    expected_cases = {case for case, _, _ in CLAIMS}
    actual = {row["case"]["id"]: row for row in pilot["rows"]}
    if set(actual) != expected_cases or len(actual) != len(pilot["rows"]):
        raise ValueError("Historical case inventory changed")

    results = []
    for case, label, witness in CLAIMS:
        row = actual[case]
        symbolic = row["symbolic"]
        if symbolic["disposition"] != label or symbolic["witness"] != (witness[0] if witness else None):
            raise ValueError(f"Independent derivation differs for {case}: {symbolic}")
        result = {
            "case": case,
            "independent_label": label,
            "least_violation": dict(zip(("size", "cost", "budget"), witness)) if witness else None,
            "symbolic": symbolic["disposition"],
            "manual": row["manual_budget_vc"]["disposition"],
            "finite": row["finite_scaling"]["disposition"],
            "kernel": row["kernel_audit"]["disposition"],
        }
        results.append(result)
    return results


def metrics(rows, route, verdict):
    """Count correct verdicts, promotions and omissions on the stated denominator."""
    paired = [(row["independent_label"], verdict(row[route])) for row in rows]
    actual_proofs = [label for label, decision in paired if decision == "proved"]
    actual_refutations = [label for label, decision in paired if decision == "refuted"]
    return {
        "unconditional_proof_precision": [actual_proofs.count("proved"), len(actual_proofs)],
        "refutation_precision": [actual_refutations.count("refuted"), len(actual_refutations)],
        "false_proofs": sum(label != "proved" for label in actual_proofs),
        "false_proofs_on_refuted_cases": actual_proofs.count("refuted"),
        "missed_violations": sum(label == "refuted" and decision != "refuted" for label, decision in paired),
        "conditional": sum(decision == "conditional" for _, decision in paired),
        "abstentions": sum(decision == "unknown" for _, decision in paired),
        "exclusions": sum(decision == "unsupported" for _, decision in paired),
        "empirical_agreements": sum(decision == "finite-agreement" for _, decision in paired),
    }


def controls(lean):
    """Cross-check a sufficient-only proof rule and the bounded witness search."""
    spec = importlib.util.spec_from_file_location("inference_vectors", PILOT / "run.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    tests = (
        ("coefficient-incomplete", "sum-steps", (0, 0, 1, 0), "proved", None),
        ("late-square", "rectangular-steps", (5000, 0, 0, 0), "refuted", 71),
    )
    observed = []
    for case, subject, bound, label, witness in tests:
        request = module.Case(case, subject, bound, label)
        result, _ = module.symbolic(request)
        if result != "unknown":
            raise ValueError(f"Expected an abstention for {case}, got {result}")
        observed.append({"case": case, "expected": label, "witness": witness, "symbolic": result})
    result = subprocess.check_output(
        [lean, "-DwarningAsError=true", HERE / "boundaries.lean"],
        cwd=ROOT, text=True, timeout=60,
    )
    if "sorryAx" in result or "late_square_violation" not in result or "linear_le_square" not in result:
        raise ValueError(f"Unexpected axiom audit: {result}")
    return {"cases": observed, "lean_axioms": result.splitlines()}


def run(lean):
    """Build the stable machine-readable evidence receipt."""
    rows = compare(rerun_locked_pilot(lean))
    if Counter(row["independent_label"] for row in rows) != {
        "proved": 3, "refuted": 5, "conditional": 1, "unknown": 1, "unsupported": 4,
    }:
        raise ValueError("Case accounting changed")
    manual = {"kernel-checked": "proved", "kernel-checked-under-foreign-assumption": "conditional"}
    return {
        "baseline": SOURCE,
        "python": sys.version.split()[0],
        "lean": subprocess.check_output([lean, "--version"], text=True, timeout=15).strip(),
        "source_sha256": {path.relative_to(ROOT).as_posix(): sha256_file(path) for path in (
            PILOT / "evidence.json", PILOT / "run.py", HERE / "boundaries.lean", Path(__file__),
        )},
        "rows": rows,
        "metrics": {
            "manual": metrics(rows, "manual", lambda x: manual.get(x, x)),
            "symbolic": metrics(rows, "symbolic", lambda x: x),
            "finite": metrics(rows, "finite", lambda x: {"visible-witness": "refuted", "abstain": "unknown"}.get(x, x)),
            "unsafe_finite_promotion": metrics(rows, "finite", lambda x: {
                "visible-witness": "refuted", "abstain": "unknown", "finite-agreement": "proved",
            }[x]),
        },
        "controls": controls(lean),
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lean", required=True, type=Path)
    args = parser.parse_args()
    print(json.dumps(run(args.lean.resolve()), indent=2, sort_keys=True))
