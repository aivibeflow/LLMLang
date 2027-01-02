"""Compare the fixed reference with complete, non-searching truth tables."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import sys

from reference import Disposition, Literal, Variable, decide

HERE = Path(__file__).resolve().parent
BASELINE = "6c97c836349369c51a6630618b54a42a5ad1ba09"
INPUTS = HERE.parent / "LRAT-CHECKER-BASELINE-01" / "evidence.json"
VALUATIONS = tuple(product((False, True), repeat=2))


def complete_cnf_table(cnf):
    """Read signed input directly as four simultaneous Boolean coordinates."""
    coordinates = {1: 0b1100, -1: 0b0011, 2: 0b1010, -2: 0b0101}
    satisfying = 0b1111
    for row in cnf:
        satisfied = 0
        for literal in row:
            satisfied |= coordinates[literal]
        satisfying &= satisfied
    return satisfying


def archived_cases(raw):
    positive = json.loads(raw)["positive_inputs"]
    for name in ("unit", "four", "sat", "swapped"):
        header, *rows = positive[name]["cnf"].splitlines()
        prefix, kind, declared, count = header.split()
        assert (prefix, kind) == ("p", "cnf") and 0 < int(declared) <= 2
        parsed = [tuple(map(int, row.split())) for row in rows]
        assert len(parsed) == int(count)
        assert all(row[-1] == 0 and all(0 < abs(lit) <= int(declared) for lit in row[:-1])
                   for row in parsed)
        yield name, tuple(row[:-1] for row in parsed)


def canonical_cases():
    # Each variable is omitted (0), positive or negative in one canonical clause.
    clauses = tuple(tuple(lit for lit in pair if lit) for pair in product((0, 1, -1), (0, 2, -2)))
    for mask in range(1 << len(clauses)):
        yield mask, tuple(clause for index, clause in enumerate(clauses) if mask & (1 << index))


def check_case(name, cnf):
    exact_models = complete_cnf_table(cnf)
    typed = tuple(tuple(Literal(Variable(abs(lit)), lit > 0) for lit in row) for row in cnf)
    unlimited = decide(typed)
    assert unlimited.disposition is (Disposition.SAT if exact_models else Disposition.UNSAT), name
    assert 1 <= unlimited.visits <= 7
    if exact_models:
        assert unlimited.model in VALUATIONS and exact_models & (1 << VALUATIONS.index(unlimited.model)), name
    else:
        assert unlimited.model is None, name
    for limit in range(unlimited.visits):
        truncated = decide(typed, limit)
        assert (truncated.disposition, truncated.model, truncated.visits) == (Disposition.EXHAUSTED, None, limit), name
    for limit in (unlimited.visits, unlimited.visits + 1):
        assert decide(typed, limit) == unlimited, name
    return [name, exact_models, unlimited.disposition.value, unlimited.model, unlimited.visits]


def main():
    assert __debug__
    raw = INPUTS.read_bytes()
    canonical = [check_case(name, cnf) for name, cnf in canonical_cases()]
    additional_inputs = dict(archived_cases(raw)) | {
        "tautology": ((1, -1),),
        "tautology-plus-unit": ((1, -1), (2,)),
        "tautology-plus-contradiction": ((1, -1), (2,), (-2,)),
        "duplicate-literal": ((1, 1),),
    }
    additional = {name: {"clauses": cnf, "row": check_case(name, cnf)} for name, cnf in additional_inputs.items()}
    all_rows = canonical + [item["row"] for item in additional.values()]
    print(json.dumps({
        "baseline": BASELINE, "python": platform.python_version(),
        "archived_source_sha256": sha256(raw).hexdigest(),
        "columns": ["case", "truth_mask", "result", "model", "unlimited_visits"],
        "valuation_order": VALUATIONS, "canonical": canonical, "additional": additional,
        "canonical_dispositions": Counter(row[2] for row in canonical),
        "canonical_visits": Counter(row[4] for row in canonical),
        "unlimited_runs": len(all_rows), "limited_runs": sum(row[4] + 2 for row in all_rows),
        "limited_exhausted": sum(row[4] for row in all_rows),
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
