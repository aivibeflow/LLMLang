"""Recompute exact POB-005 route and relation counts from the archived raw ledger."""

import argparse
from collections import Counter
import gzip
from itertools import combinations
import json
from pathlib import Path
import re

INTEGER = r"(?:[0-9]+|\(- [0-9]+\))"
ASSERTION = re.compile(rf"\(assert \(not \(= ({INTEGER}) ({INTEGER})\)\)\)\n")
DOMAIN = set(combinations(range(-2, 3), 3))
FAILURE = {"reference": None, "drop_left": "old_left_present", "wrong_root": "promoted_root"}


def read(path):
    if path.suffix == ".gz":
        return json.loads(gzip.decompress(path.read_bytes()))
    return json.loads(path.read_bytes())


def numeral(value):
    """Render exact SMT-LIB integer tokens for the observed literal domain."""
    return str(value) if value >= 0 else f"(- {-value})"


def wire_counts(records):
    """Separate compatibility queries from actual negated literal construction goals."""
    result = Counter()
    compatibility = 0
    for wire, multiplicity in records.items():
        match = ASSERTION.fullmatch(wire)
        if match:
            result[match.groups()] += multiplicity
        else:
            assert wire.startswith("(declare-const field_0 Int)\n"), wire
            rules = re.findall(r":named rule_([0-9]+)", wire)
            declarations = re.findall(r"^\(declare-const field_([0-9]+) Int\)$", wire, re.MULTILINE)
            assert rules == list("0123") and declarations == list("0123456"), wire
            compatibility += multiplicity
    return result, compatibility


def verify_symbolic(ledger):
    result = Counter()
    for records in ledger["records"].values():
        row, = records
        assert row["gate"] == "VerificationFailed" and row["report_status"] == "UNSUPPORTED"
        assert not row["checks"] and {tuple(case["input"]) for case in row["independent"]} == DOMAIN
        assert {failure["evidence"]["rule_hash"] for failure in row["diagnostics"]} == {
            rule["ruleHash"] for rule in row["rules"].values()
        }
        for failure in row["diagnostics"]:
            assert failure["kind"] == "unsupported-state-contract"
            assert failure["evidence"]["reason"] == "the verifier has no model for the required structure state checks"
        for inputs in row["query_inputs_and_counts"].values():
            negated, compatibility = wire_counts(inputs)
            assert not negated
            result["compatibility_queries"] += compatibility
        result["refused_functions"] += 1
        result["unmodeled_invariants"] += len(row["diagnostics"])
    return dict(result)


def verify_concrete(ledger):
    output = {}
    for variant, records in ledger["records"].items():
        failures = Counter()
        phases = Counter()
        observed = set()
        for row in records:
            case, = row["independent"]
            triple = tuple(case["input"])
            assert triple in DOMAIN and triple not in observed
            observed.add(triple)
            a, b, c = triple
            fields = case["fields"]
            # Derive expected role equalities from independently enumerated input positions.
            direct = {
                "promoted_root": (fields["key"], c), "old_root": (fields["left.key"], b),
                "old_left_key": (fields["left.left.key"], a), "old_left_present": (fields["left.left.present"], 1),
            }
            by_phase = {}
            for phase, inputs in row["query_inputs_and_counts"].items():
                by_phase[phase], compatibility = wire_counts(inputs)
                phases[f"{phase}_construction_queries"] += sum(by_phase[phase].values())
                phases[f"{phase}_compatibility_queries"] += compatibility
            for label, (left, right) in direct.items():
                check = row["checks"][label]
                assert check["state"] == fields and check["rule_hash"] == row["rules"][label]["ruleHash"]
                assert check["status"] == ("VERIFIED" if left == right else "REJECTED")
                if check["status"] == "REJECTED":
                    failures[label] += 1
            assert by_phase["preview"] == Counter((numeral(left), numeral(right))
                                                  for left, right in direct.values())
            assert by_phase["commit"] == (by_phase["preview"] if FAILURE[variant] else Counter())
            assert row["gate"] == ("VerificationFailed" if FAILURE[variant] else "published")
        assert observed == DOMAIN
        assert failures == (Counter({FAILURE[variant]: len(DOMAIN)}) if FAILURE[variant] else Counter())
        output[variant] = {"inputs": len(observed), "rejected_rules": dict(failures),
                           "solver_requests": dict(phases)}
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("symbolic", "concrete"):
        parser.add_argument(label, type=Path)
    args = parser.parse_args()
    result = {"symbolic": verify_symbolic(read(args.symbolic)), "concrete": verify_concrete(read(args.concrete))}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
