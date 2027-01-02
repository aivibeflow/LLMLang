"""Independently reconstruct POB-036 bit observations and ground captured arithmetic queries."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess


ROOT_PATH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
SIGN = 1 << 63
FRACTION = (1 << 52) - 1
EXPONENT = 0x7FF << 52


def nan(word):
    """Identify a NaN class without assuming anything about its payload."""
    return word & EXPONENT == EXPONENT and word & FRACTION != 0


def observations(before, after):
    """Compute the exact benchmark O1 and O2 bits independently of float evaluation."""
    infinity = (before & (SIGN - 1)) == EXPONENT
    classification = nan(before) == nan(after) and (not infinity or before == after)
    value = nan(after) if nan(before) else before == after
    return classification, value


def sign_oracle(domain, variant):
    """Use strict RNE signed-zero arithmetic and exact representation for the named fixtures."""
    return {label: 0 if label == "-0" and variant == "arithmetic" else word
            for label, word in domain.items()}


def check_finite_corpus(oracle_source, domain):
    """Recalculate all strict and excluded finite rows from words and compare the corpus."""
    variant_names = {"reference": "identity", "alternative": "round_trip", "mutation": "arithmetic"}
    cases = {}
    for name, observed in variant_names.items():
        records = []
        for (strict, label), admitted, first, second in oracle_source["ieee_edges"](name):
            candidate = observed if strict else "arithmetic"
            word = domain[label]
            result = sign_oracle(domain, candidate)[label]
            expected = observations(word, result)
            assert admitted == strict and expected == (first, second)
            records.append({"strict": strict, "name": label, "admitted": admitted,
                            "O1": expected[0], "O2": expected[1]})
        assert len(records) == 14
        cases[name] = records
    return cases


def exact_roles(row):
    """Reconstruct saved obligation identifiers from domain prefix and canonical row bytes."""
    roles = {}
    for run in row["ordinary"]["runs"]:
        obligation = run["obligation"]
        fields = {key: value for key, value in obligation.items() if key != "obligation_hash"}
        encoded = json.dumps(["llmlang-verification-obligation/v1", fields],
                             sort_keys=True, separators=(",", ":")).encode()
        assert sha256(encoded).hexdigest() == obligation["obligation_hash"]
        role = (obligation["caller_impl_hash"], obligation["kind"])
        assert role not in roles
        roles[role] = run["status"]
    return roles


def grounded_arithmetic(evidence, raw, z3, domain):
    """Pin the exact incoming bitvector in the recorded violated-body goal query."""
    rows = {}
    for profile in ("arithmetic_full", "arithmetic_o1"):
        actual = []
        for query in evidence["rows"][profile]["ordinary"]["wire"]:
            captured = (raw / (query["sha256"] + ".smt2")).read_bytes()
            assert sha256(captured).hexdigest() == query["sha256"]
            text = captured.decode()
            assertions = [line for line in text.splitlines() if line.startswith("(assert ")]
            if "fp.add RNE" in text and len(assertions) == 3:
                actual.append((query, text))
        (query, text), = actual
        assert "(declare-const v0 (_ BitVec 64))" in text and text.endswith("(check-sat)\n")
        inputs = []
        suffix = []
        for label, word in domain.items():
            suffix.extend(("(push)", f"(assert (= v0 #x{word:016x}))", "(check-sat)", "(pop)"))
            mismatch = profile == "arithmetic_full" and word == SIGN
            inputs.append({"input": label, "bits": f"{word:016x}", "expected": "sat" if mismatch else "unsat"})
        pinned = text.removesuffix("(check-sat)\n") + "\n".join(suffix) + "\n"
        outcome = subprocess.run([z3, "-in", "-smt2"], check=True, capture_output=True, timeout=15,
                                 text=True, input=pinned)
        assert not outcome.stderr
        for item, result in zip(inputs, outcome.stdout.splitlines(), strict=True):
            assert item["expected"] == result
            item["observed"] = result
        rows[profile] = {"wire": query, "grounded": inputs}
    return rows


def audit(args):
    """Check ordinary saved roles, actual C words and the exact negative solver witness."""
    evidence = json.loads(args.receipt.read_text())
    assert sha256(args.z3.read_bytes()).hexdigest() == evidence["tools"]["z3"]
    domain = {label: int(word, 16) for label, word in evidence["domain"]}
    available = args.checkout / ROOT_PATH / "composed_oracles.py"
    assert sha256(available.read_bytes()).hexdigest() == evidence["source_pins"][f"{ROOT_PATH}/composed_oracles.py"]
    corpus = runpy.run_path(str(available))
    assert len(domain) == 7
    expected_roles = {
        "identity_full": ("VERIFIED", "VERIFIED"),
        "round_trip_full": ("VERIFIED", "VERIFIED"),
        "arithmetic_o1": ("VERIFIED", "VERIFIED"),
        "arithmetic_full": ("REJECTED", "VERIFIED"),
    }
    for profile, (body, refinement) in expected_roles.items():
        row = evidence["rows"][profile]
        subject, = row["graph"]
        assert exact_roles(row) == {(subject["implementation"], "body_conformance"): body,
                                    (subject["implementation"], "public_refinement"): refinement}
        assert row["admission"] == ("VerificationFailed" if profile == "arithmetic_full" else "published")
    failed, = [row for row in evidence["rows"]["arithmetic_full"]["ordinary"]["floating"]
               if row["kind"] == "body_conformance"]
    assert failed["counterexample"] == {"value": {"bits": "0x8000000000000000", "type": "F64"},
                                        "result": {"bits": "0x0000000000000000", "type": "F64"}}
    assert failed["rule_hash"] in {
        row["ruleHash"] for row in evidence["rows"]["arithmetic_full"]["graph"][0]["rules"]
        if row["predicate"]["expression"] == "is_nan(value) or bits(result) == bits(value)"
    }
    identity = sorted(row["normalized_sha256"] for row in evidence["rows"]["identity_full"]["ordinary"]["wire"])
    alternative = sorted(row["normalized_sha256"] for row in evidence["rows"]["round_trip_full"]["ordinary"]["wire"])
    assert identity == alternative
    native = evidence["rows"]["native"]
    assert native["admission"] == "published"
    assert set(exact_roles(native).values()) == {"VERIFIED"} and len(exact_roles(native)) == 6
    observed = {}
    for variant, words in native["output"]["observations"].items():
        assert len(words) == 7
        predicted = sign_oracle(domain, variant)
        scope = []
        for label, before in domain.items():
            actual = int(words[label], 16)
            assert observations(before, actual) == observations(before, predicted[label])
            first, second = observations(before, actual)
            assert first and second == (label != "-0" or variant != "arithmetic")
            scope.append({"input": label, "before": f"{before:016x}", "after": words[label],
                          "O1": first, "O2": second})
        observed[variant] = scope
    return {"corpus_rows": check_finite_corpus(corpus, domain), "native_observations": observed,
            "detached_groundings": grounded_arithmetic(evidence, args.raw, args.z3, domain)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "receipt", "raw", "z3"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    print(json.dumps(audit(args), sort_keys=True, indent=2))
