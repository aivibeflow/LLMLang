"""Open organizer commitments privately and verify stock observations by token replay."""
import argparse
from hashlib import sha256
from collections import Counter
import json
from itertools import product
from operator import itemgetter
from pathlib import Path

from custody import AXES, BASELINE, HERE, INVENTORY, STARTERS, commitment, private_read, restricted
from oracle import expected_rows

REFERENCES = HERE / "organizer-audit.json"
COMMITMENTS = HERE / "private-commitments.json"


def public_structure():
    root = HERE.parents[3]
    brief = (root / "agent-test-tasks/examples/T07-stock-ledger.md").read_text()
    prior = (HERE.parent / "T07-STOCK-LEDGER-01/run.py").read_text()
    assert "There is no replenishment." in brief
    assert "No order identities are needed yet." in brief
    assert "minimum reserve" not in brief.lower()
    assert '"pending"' not in prior and '"policy"' not in prior
    assert "EXPECTED_MISMATCHES" in prior


def audit(root):
    public_structure()
    records = private_read(root, "manifest.json")
    expected_matrix = set(product(AXES, STARTERS))
    cases = [entry["case"] for entry in records]
    assert len(cases) == 10
    assert len({case["id"] for case in cases}) == 10
    assert Counter((case["axis"], case["starter"]) for case in cases) == dict.fromkeys(expected_matrix, 1)
    for case in cases:
        assert case["baseline"] == BASELINE and case["parent"] == "T07"
        assert case["split"] == "held_development" and case["rule_inventory"] == INVENTORY
        assert 0 <= case["prior_hold"] < case["total"] <= 20
        assert (case["prior_hold"] > 0) == (case["starter"] == STARTERS[1])
        assert case["limit"] > 0 and case["permissions"] == "organizer_only_local"
        assert all(len(row) == 2 and 0 <= row[0] <= 2 and 1 <= row[1] <= 20 for row in case["script"])
    first = private_read(root, "observation-first.json")
    second = private_read(root, "observation-second.json")
    assert first == second and first["base"] == BASELINE
    expected = {variant: [] for variant in ("reference", "omitted_policy")}
    coverage = Counter()
    for index, case in enumerate(cases):
        wanted = list(expected_rows(index, case))
        control = list(expected_rows(index, case, apply_policy=False))
        assert len(wanted) == len(control)
        different = next(i for i, pair in enumerate(zip(wanted, control, strict=True)) if pair[0] != pair[1])
        assert wanted[different][1] >= 0 and wanted[different][2] in (2, 3)
        assert any(row[1] >= 0 and row[2] == 0 for row in wanted)
        assert any(row[1] >= 0 and row[2] == 1 for row in wanted)
        for before, after in zip(wanted, wanted[1:]):
            if after[2] in (1, 3):
                assert after[3:] == before[3:]
            if after[2] == 2:
                assert after[3:7] == before[3:7] and after[7] > before[7]
        if case["prior_hold"]:
            assert wanted[0][1:6] == [-2, 0, case["total"] - case["prior_hold"], case["prior_hold"], 0]
        expected["reference"].extend(wanted)
        expected["omitted_policy"].extend(control)
        coverage["distinct_policy_omissions"] += 1
        coverage["post_activation_command_steps"] += len(case["script"])
        coverage["actual_preexisting_native_hold_steps"] += bool(case["prior_hold"])
        coverage["policy_activation_steps"] += 1
        coverage["unchanged_refusal_steps"] += sum(row[2] in (1, 3) for row in wanted)
        coverage["separate_backorder_admissions"] += sum(row[2] == 2 for row in wanted)
    for variant, options in first["rows"].items():
        assert options["verifier"] == "NO_OBLIGATIONS"
        for optimization in ("optimized", "unoptimized"):
            assert options[optimization] == expected[variant], (variant, optimization)
    disclosed = {
        "server_sha256": first["server_sha256"], "baseline": first["base"],
        "python": first["python"], "rustc": first["rustc"],
        "inputs_sha256": {name: sha256((HERE / name).read_bytes()).hexdigest()
                          for name in ("bodies.json", "check.py", "drive.rs", "oracle.py", "protocol.json")},
        "coverage": dict(coverage), "native_reference_rows_per_optimization": len(expected["reference"]),
        "native_omission_rows_per_optimization": len(expected["omitted_policy"]),
        "matched_optimizations": 2, "matching_hash_seed_executions": 2,
        "reference_divergences": 0, "independently_reviewed_participant_trials": 0,
        "formal_boundary": first["formal_boundary"],
        "behavioral_dispositions": {variant: data["verifier"] for variant, data in first["rows"].items()},
        "private_review_scope": "No separate human reviewer. Independent stock-unit oracle and distinct native implementation.",
    }
    commitments = [{"id": entry["case"]["id"], "sha256": commitment(entry)} for entry in records]
    return disclosed, {"commitment_format": "LLMLang:T07:stock:v1; per-case random 256-bit salt",
                       "distinct_commitments": len(set(map(itemgetter("sha256"), commitments))),
                       "cases": sorted(commitments, key=itemgetter("id"))}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--private-root", type=restricted)
    parser.add_argument("--emit", choices=("aggregate", "commitments"))
    args = parser.parse_args()
    public_structure()
    if args.private_root:
        try:
            aggregate, commitments = audit(args.private_root)
            if args.emit:
                print(json.dumps(aggregate if args.emit == "aggregate" else commitments, indent=2, sort_keys=True))
            else:
                assert aggregate == json.loads(REFERENCES.read_bytes())
                assert commitments == json.loads(COMMITMENTS.read_bytes())
        except Exception:
            raise SystemExit("Private T07 audit failed; no case details were emitted.") from None
    elif args.emit:
        parser.error("private custody is required to emit")
    else:
        archived = json.loads(COMMITMENTS.read_bytes())
        assert len(archived["cases"]) == archived["distinct_commitments"] == 10
        assert len({row["sha256"] for row in archived["cases"]}) == 10
        assert all(len(row["sha256"]) == 64 and len(row["id"]) == 24 for row in archived["cases"])
        aggregate = json.loads(REFERENCES.read_bytes())
        assert aggregate["coverage"]["distinct_policy_omissions"] == 10
        assert aggregate["coverage"]["actual_preexisting_native_hold_steps"] == 5
        assert aggregate["formal_boundary"]["status"] == "UNSUPPORTED"
