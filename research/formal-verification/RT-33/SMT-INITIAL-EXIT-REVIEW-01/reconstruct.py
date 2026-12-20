"""Independently recompute bounded truth labels and planned work units from the receipts."""
import argparse
from collections import Counter
from fractions import Fraction
from hashlib import sha256
from itertools import product
import json
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("rt33", type=Path)
args = parser.parse_args()


def read(relative):
    return json.loads((args.rt33 / relative).read_text())


cohort = read("SMT-EXACT-COHORT-01/evidence.json")
lrat = read("LRAT-CHECKER-BASELINE-01/evidence.json")
division = read("SMT-SIGNED-DIVISION-SEMANTICS-01/evidence.json")
bv = read("TINY-BV-CHECKED-BOUNDARY-01/evidence.json")
trust = read("SMT-INITIAL-TRUST-BENCHMARK-01/manifest.json")
pdg = read("VCG-CHECKER-PDG-01/evidence.json")
kernel = read("SMT-KERNEL-EXPORT-RECHECK-01/evidence.json")
public = read("SMT-LIB-SUBMISSIONS-SUDOKU-01/evidence.json")["cases"]
dimacs = {}
for name, row in lrat["positive_inputs"].items():
    header, *lines = row["cnf"].splitlines()
    tag, grammar, variables, size = header.split()
    assert (tag, grammar) == ("p", "cnf")
    clauses = [list(map(int, line.split())) for line in lines]
    assert len(clauses) == int(size) and all(clause[-1] == 0 for clause in clauses)
    models = []
    for valuation in product((False, True), repeat=int(variables)):
        if all(any(valuation[abs(lit) - 1] == (lit > 0) for lit in clause[:-1]) for clause in clauses):
            models.append(valuation)
    label = "sat" if models else "unsat"
    expected = cohort["cases"]["DIMACS"][name]
    assert expected["expect"] == label
    assert expected["wire_sha256"] == sha256(row["cnf"].encode()).hexdigest()
    dimacs[name] = label

signed_view = tuple(range(8)) + tuple(range(-8, 0))
width = 4
Word = range(1 << width)
signed_values = set(signed_view)

def classify(v, domain):
    return ["value", v & 0xF] if v in domain else ["overflow"]

for left, right in product(Word, repeat=2):
    value = bv["independent_math_oracle_rows"][16 * left + right]
    pairs = [(signed_view[left], signed_view[right], signed_values), (left, right, Word)]
    additions = [classify(a + b, dom) for a, b, dom in pairs]
    shifts = [classify(a << right, dom) if right < width else ["invalid_count"] for a, _, dom in pairs]
    assert value == additions + shifts, (left, right, value)

mismatches, classes = 0, Counter()
for entry in division["oracle_rows"]:
    a, b = entry["left"], entry["right"]
    if b == 0:
        assert entry["source"] == "divisionByZero"
        assert entry["smt_word"] == (1 if a < 0 else 15)
        classes["divisionByZero"] += 1
        continue
    truncated = int(Fraction(a, b))
    quotient = (a - a % abs(b)) // b
    assert entry["euclidean"] == quotient and entry["smt_word"] == (truncated & 0xF)
    if truncated in signed_values:
        assert entry["source"] == truncated
        classes["representable"] += 1
        mismatches += quotient != truncated
    else:
        assert entry["source"] == "overflow" and (a, b) == (-8, -1)
        classes["overflow"] += 1
assert len({(row["left"], row["right"]) for row in division["oracle_rows"]}) == 256
assert mismatches == 81
profiles = {}
for key, rows in cohort["cases"].items():
    items = rows["independent_oracle_rows"] if key == "QF_BV" else rows.values()
    profiles[key] = dict(Counter(row["expect"] for row in items))
assert profiles == cohort["counts"]
assert sum(row.get("sat", 0) for row in profiles.values()) == 275
assert sum(row.get("unsat", 0) for row in profiles.values()) == 22
assert set(public) == {"RC-02", "RC-04", "RF-03", "SWAPPED-RC-02"}
originals = [row for row in public.values() if "git_blob" in row]
assert len(originals) == 3
reference_units = len(dimacs) - 1 + 2 * (len(cohort["cases"]["QF_LIA"]) + len(cohort["cases"]["QF_LRA"])
                                           + 1 + len(cohort["cases"]["QF_AX"]))
assert reference_units == 78
assert sum(row["physical_units_per_engine"] * len(row["solver_tools"])
           for row in trust["benchmark_samples"] if row["split"] == "frozen_reference") == reference_units
assert pdg["foreign_verdict_boundary"]["native_decide_axioms"] == 2118
assert pdg["externally_observed_verdicts"] == 24 and pdg["independent_kernel_closures"] == 12
assert {key: row["strict_nanoda"]["exit"] for key, row in kernel["root_exports"].items()} == {
    "Qualification.checked": 0, "Qualification.direct": 0, "Qualification.reported": 1,
}
print(json.dumps({
    "independently_solved_DIMACS": dimacs, "recovered_finite_add_shift_results": 1024,
    "division_results": classes, "euclidean_truncation_differences_on_representable_pairs": mismatches,
    "profile_labels": profiles, "planned_frozen_logical_queries": 296,
    "planned_frozen_processes": reference_units, "additional_public_logical_queries": len(originals),
    "additional_public_processes": 2 * len(originals), "conditional_CPC_native_axioms": 2118,
    "external_kernel_selected_dispositions": [0, 0, 1],
}, indent=2, sort_keys=True))
