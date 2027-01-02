"""Ground captured sequence queries against an independent list-update oracle."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import subprocess


def structural_checks(evidence):
    """Check exact role selection, scope differences and applicable reuse."""
    rows = evidence["experiment"]["rows"]
    first = rows["A_cold"]["runs"][0]["subject"]
    second = rows["B_rebound"]["runs"][0]["subject"]
    for field in ("caller_impl_hash", "caller_required_contract_hash"):
        assert first[field] == second[field]
    for field in ("callee_impl_hash", "obligation_hash", "verification_context_hash"):
        assert first[field] != second[field]
    callers = {name: row for name, row in rows.items() if not name.startswith("provider_")}
    for name, row in callers.items():
        assert row["ok"] and row["status"] == "VERIFIED"
        observed, = [proof["subject"] for proof in row["runs"]]
        assert observed == (first if name.startswith("A") else second)
        body, refinement = sorted(row["checks"], key=lambda check: check["kind"])
        assert body["kind"] == "body_conformance" and refinement["kind"] == "call_refinement"
        assert body["implementation_hash"] == refinement["implementation_hash"] == observed["callee_impl_hash"]
        assert refinement["caller_impl_hash"] == observed["caller_impl_hash"]
        assert refinement["contract_hash"] == observed["caller_required_contract_hash"]
        expected_calls = int(name == "B_fresh")
        assert body["solver_check"] is bool(expected_calls) and refinement["solver_check"] is False
        assert row["direct_z3_checks"] == expected_calls == len(row["wires"])
    assert rows["provider_bad"]["status"] == "UNKNOWN" and not rows["provider_bad"]["ok"]
    assert rows["provider_bad"]["publication"] == "VerificationFailed"
    for label in ("provider_A", "provider_B", "B_unselected_edit", "B_fresh"):
        assert rows[label]["publication"] == "published"
    query_a, = rows["provider_A"]["wires"]
    query_b, = rows["provider_B"]["wires"]
    query_fresh, = rows["B_fresh"]["wires"]
    assert query_a["normalized_sha256"] != query_b["normalized_sha256"] == query_fresh["normalized_sha256"]
    return {"caller_scopes": {"A": first, "B": second},
            "caller_solver_counts": {name: row["direct_z3_checks"] for name, row in callers.items()}}


def grounds(label):
    """Generate bounded observations using a separately implemented list update."""
    rows = []
    for capacity in range(1, 5):
        for cursor, value in product(range(capacity + 1), (0, 7, 17)):
            initial = list(range(20, 20 + capacity))
            expected = initial.copy()
            mutation = initial.copy()
            if cursor < capacity:
                expected[cursor] = value
                mutation[cursor] = 7
            storage = "((as const (Array Int Int)) 0)"
            for index, element in enumerate(initial):
                storage = f"(store {storage} {index} {element})"
            bindings = f"(assert (and (= len {capacity}) (= cursor {cursor}) (= byte {value}) (= storage {storage})))"
            rows.append({"capacity": capacity, "prefix": cursor, "byte": value, "before": initial,
                         "expected_after": expected, "expected_result": min(cursor + 1, capacity),
                         "wrong_byte_after": mutation, "bindings": bindings,
                         "expected_query_result": "sat" if label == "bad" and mutation != expected else "unsat"})
    return rows


def audit(evidence, queries, z3):
    """Compare actual grounded solver responses against exact finite oracle expectations."""
    assert sha256(z3.read_bytes()).hexdigest() == evidence["tools"]["z3"]
    structural = structural_checks(evidence)
    outcomes = {}
    for name in ("A", "B", "bad"):
        query, = evidence["experiment"]["rows"]["provider_" + name]["wires"]
        archived = queries / (query["exact_sha256"] + ".smt2")
        exact = archived.read_bytes()
        assert sha256(exact).hexdigest() == query["exact_sha256"]
        normalized = re.sub(rb"(?m)^\(set-option :timeout [0-9]+\)$", b"(set-option :timeout OBSERVED)", exact)
        assert sha256(normalized).hexdigest() == query["normalized_sha256"]
        decoded = exact.decode()
        assert decoded.startswith("(reset)\n") and decoded.endswith("(check-sat)\n")
        rows = grounds(name)
        base = decoded.removesuffix("(check-sat)\n")
        added = "\n".join("(push)\n" + row["bindings"] + "\n(check-sat)\n(pop)" for row in rows)
        result = subprocess.run([z3, "-in", "-smt2"], input=base + added + "\n",
                                capture_output=True, check=True, text=True, timeout=15)
        assert not result.stderr
        for row, actual in zip(rows, result.stdout.splitlines(), strict=True):
            assert actual == row["expected_query_result"], (name, row, actual)
            row["actual_query_result"] = actual
        outcomes[name] = {"normalized_query": query["normalized_sha256"], "finite_groundings": rows,
                          "sat": sum(row["actual_query_result"] == "sat" for row in rows),
                          "unsat": sum(row["actual_query_result"] == "unsat" for row in rows)}
    return {"scope_evidence": structural, "outcomes": outcomes}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("evidence", "queries", "z3"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    print(json.dumps(audit(json.loads(args.evidence.read_text()), args.queries, args.z3), indent=2, sort_keys=True))
