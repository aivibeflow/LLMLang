"""Independently compare signed-list oracles, exact role records and solver streams."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import subprocess


VALUES = (-1, 0, 1)
DOMAIN = set(product(range(4), VALUES, VALUES, VALUES, VALUES))
LOGICAL = [(word, needle) for length in range(4) for word in product(VALUES, repeat=length) for needle in VALUES]
VARIANTS = ("reference", "last", "skip_first")
WIRE = re.compile(r"\(reset\)\n(.*?)\n\(check-sat\)", re.S)


def expected(word, needle, variant):
    """Calculate matches independently by inspecting the entire logical list."""
    indices = [index for index, item in enumerate(word) if item == needle]
    if variant == "skip_first":
        indices = [index for index in indices if index != 0]
    if not indices:
        return -1
    return max(indices) if variant == "last" else min(indices)


def summarize(records, variant):
    """Count input coverage, padding invariance and extensional differences."""
    points = {tuple(row[:-1]): row[-1] for row in records}
    assert len(records) == len(points) == 324 and points.keys() == DOMAIN
    failures, logical_pairs, repetitive = set(), set(), set()
    carrier_failures = 0
    for key, actual in points.items():
        length, a, b, c, needle = key
        word = (a, b, c)[:length]
        pair = (word, needle)
        logical_pairs.add(pair)
        if word.count(needle) >= 2:
            repetitive.add(pair)
        assert actual == expected(word, needle, variant)
        if actual != expected(word, needle, "reference"):
            failures.add(pair)
            carrier_failures += 1
    assert logical_pairs == set(LOGICAL) and len(repetitive) == 24
    assert (len(failures), carrier_failures) == {
        "reference": (0, 0), "last": (24, 30), "skip_first": (39, 81)
    }[variant]
    return {"logical_cases": len(logical_pairs), "carrier_cases": len(points),
            "logical_differences": len(failures), "carrier_differences": carrier_failures,
            "logical_repeated_match_cases": len(repetitive),
            "first_difference": min(failures, key=lambda pair: (len(pair[0]), pair)) if failures else None}


def run_solver(z3, script):
    """Replay an exact SMT script or its declared finite grounding."""
    result = subprocess.run([z3, "-in", "-smt2"], input=script, capture_output=True, timeout=60, check=True, text=True)
    assert not result.stderr and "(error" not in result.stdout
    return [line for line in result.stdout.splitlines() if line in ("sat", "unsat", "unknown")]


def grounded(z3, query, status):
    """Fix all logical list/needle inputs without pinning the proof's cursor."""
    base = "((as const (Array Int (_ BitVec 8))) #x00)"
    requests = [query]
    for word, needle in LOGICAL:
        array = base
        for index, item in enumerate(word):
            array = f"(store {array} {index} #x{item + 1:02x})"
        requests.extend(("(push 1)", f"(assert (= len {len(word)}))", f"(assert (= bytes {array}))",
                         f"(assert (= needle #x{needle + 1:02x}))", "(check-sat)", "(pop 1)"))
    verdicts = run_solver(z3, "\n".join(requests))
    assert verdicts == [status] * len(LOGICAL), verdicts
    return [{"list": word, "needle": needle, "violation_query": verdict}
            for (word, needle), verdict in zip(LOGICAL, verdicts, strict=True)]


def claim(args, name, row):
    """Tie sequence-role identities to actual proof streams or the unsupported refusal."""
    result = row["ordinary"]["report"]["report"]
    expected_status = {"reference": "VERIFIED", "last": "UNSUPPORTED", "skip_first": "UNKNOWN"}[name]
    assert result["status"] == expected_status
    assert row["gate"] == ("published" if name == "reference" else "VerificationFailed")
    open_roles = {item["obligation"]["kind"] for item in row["ordinary"]["records"]}
    assert open_roles == {"body_conformance", "public_refinement"}
    for record in row["ordinary"]["records"]:
        obligation = record["obligation"]
        assert record["status"] == expected_status and obligation["caller_impl_hash"] == row["subject"]["implementation"]
        if obligation["kind"] == "public_refinement":
            assert obligation["public_contract_hash"] == row["subject"]["contract"]
    checks = result.get("sequence_checks", [])
    if name == "last":
        assert not row["streams"] and not checks
        return {"gate": row["gate"], "status": expected_status, "submitted_query_count": 0}
    for identity in checks:
        assert identity["implementation_hash"] == row["subject"]["implementation"]
        assert identity["contract_hash"] == row["subject"]["contract"]
        assert identity["predicate"] == "first_byte(bytes, needle)" and identity["status"] == expected_status
        assert identity["solver_check"] == (identity["kind"] == "body_conformance")
        assert ("countermodel" in identity.get("reason", "")) == (name == "skip_first")
    assert {check["kind"] for check in checks} == open_roles
    filename, = row["streams"]
    material = (args.archive / name / filename).read_bytes()
    assert sha256(material).hexdigest() == Path(filename).stem
    exact = material.decode()
    status = "unsat" if name == "reference" else "sat"
    emitted = run_solver(args.z3, exact)
    assert emitted == [status] * (1 if name == "reference" else 2)
    queries = WIRE.findall(exact)
    assert len(queries) == len(emitted) and len(set(queries)) == 1
    return {"gate": row["gate"], "status": expected_status, "submitted_query_count": len(emitted),
            "exact_solver_replay": emitted, "grounded": grounded(args.z3, queries[0], status)}


def audit(args):
    """Check method separation and recompute bounded results."""
    data = json.loads(args.receipt.read_bytes())
    assert sha256(args.z3.read_bytes()).hexdigest() == data["tools"]["z3"]
    native = data["native"]
    assert native["ordinary"]["report"]["status"] == "NO_OBLIGATIONS"
    modes = {}
    for mode, values in native["modes"].items():
        assert values["verification_status"] == "unchecked"
        modes[mode] = {name: summarize(values["rows"][name], name) for name in VARIANTS}
    return {"native": modes, "proof": {name: claim(args, name, data["claims"][name]) for name in VARIANTS}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("receipt", "archive", "z3"):
        parser.add_argument(key, type=Path)
    print(json.dumps(audit(parser.parse_args()), indent=2, sort_keys=True))
