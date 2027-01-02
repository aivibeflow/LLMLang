"""Check one generation-sensitive result against actual Boogie and finite semantics."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy

BENCHMARK = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
INPUTS = tuple(product((0, 1), range(3), range(3), (0, 1)))
GLOBALS = {"__builtins__": {}}


def return_code(inputs, variant):
    """Derive independent admission and sentinel behavior from the exact coordinates."""
    enabled, issued, current, live = inputs
    admitted = bool(live) and (variant == "live_only" or not enabled or issued == current)
    if not admitted:
        return -1
    return 0 if variant == "zero_present" and enabled else current


def expectations(inputs, variant):
    """Compare observed admission and value with the independent strong goal."""
    _, issued, current, live = inputs
    actual = return_code(inputs, variant)
    required = current if issued == current and live else -1
    return (actual >= 0) == (required >= 0), actual == required


def pinned(args, evidence, relative):
    """Reuse archived interpreters without trusting newer mutable copies."""
    source = args.checkout / relative
    assert sha256(source.read_bytes()).hexdigest() == evidence["sources"][relative]
    return runpy.run_path(str(source))


def corpus(oracle):
    """Recompute all original benchmark outcomes, including excluded rows."""
    variants = {"reference": "reference", "alternative": "paired", "mutation": "live_only"}
    rows = []
    for original, variant in variants.items():
        for values, admitted, first, second in oracle(original):
            inputs = tuple(map(int, values))
            expected = expectations(inputs, variant)
            assert admitted == bool(inputs[0]) and (first, second) == expected
            rows.append({"variant": variant, "input": inputs, "admitted": admitted, "O1": first, "O2": second})
    assert len(rows) == 108
    assert len({(live, generation) for live, generation in product((0, 1), range(3))}) == len(
        {3 * live + generation for live, generation in product((0, 1), range(3))})
    return rows


def independent_native(receipt):
    """Compare all ordinary observed return values to the complete inert fixture domain."""
    rows = {}
    for variant, cases in receipt["native"]["observations"].items():
        entries = []
        assert tuple(tuple(row["input"]) for row in cases) == INPUTS
        for row in cases:
            coordinates = tuple(row["input"])
            assert row["output"] == return_code(coordinates, variant)
            first, second = expectations(coordinates, variant)
            entries.append({"input": coordinates, "observed": row["output"],
                            "O1": first, "O2": second, "admitted": bool(coordinates[0])})
        rows[variant] = entries
    assert len(rows) == 4
    return rows


def wire_audit(receipt, wire, parser, executor, *, positive):
    """Check actual provider bodies, admission domains and role identity crosswalk."""
    text = wire.read_text()
    assert sha256(text.encode()).hexdigest() == receipt["wire_sha256"]
    result = {}
    for variant, subject in receipt["graph"].items():
        check, = [row for row in receipt["checks"]
                  if receipt["checks_to_subject"][row["function"]]["implementation_hash"]
                  == subject["implementation"]]
        assert check["body"] == ("verified" if positive else "error")
        assert check["refinement"] == "verified"
        roles = {}
        for saved in receipt["runs"]:
            obligation = saved["obligation"]
            if obligation["caller_impl_hash"] != subject["implementation"]:
                continue
            content = {key: value for key, value in obligation.items() if key != "obligation_hash"}
            encoded = json.dumps(["llmlang-verification-obligation/v1", content],
                                 sort_keys=True, separators=(",", ":")).encode()
            assert sha256(encoded).hexdigest() == obligation["obligation_hash"]
            roles[obligation["kind"]] = saved["status"]
        assert roles == {"body_conformance": "VERIFIED" if positive else "REJECTED",
                         "public_refinement": "VERIFIED"}
        header, body = text.split("procedure " + check["body_procedure"] + "(", 1)[1].split("\n{\n", 1)
        refinement_header, refinement = text.split(
            "procedure " + check["refinement_procedure"] + "(", 1)[1].split("\n{\n", 1)
        requirement = [line.strip()[9:-1] for line in header.splitlines() if line.strip().startswith("requires ")]
        assert requirement == [line.strip()[9:-1] for line in refinement_header.splitlines()
                               if line.strip().startswith("requires ")]
        guarantee, = [line.strip()[8:-1] for line in header.splitlines()
                      if line.strip().startswith("ensures ") and "result_error == 0" in line]
        assert refinement.split("\n}\n", 1)[0].count(guarantee) == 2
        conditions = [parser["formula"](formula) for formula in requirement]
        predicate = parser["formula"](guarantee)
        statements = parser["statements"](body.split("\n}\n", 1)[0])
        counts = {"admitted": 0, "outside": 0, "refuted_O1": 0, "refuted_O2": 0}
        for candidate in INPUTS:
            environment = {f"arg_{index}": value for index, value in enumerate(candidate)}
            admitted = bool(candidate[0])
            assert all(eval(term, GLOBALS, environment) for term in conditions) == admitted
            projected, error = executor(statements, candidate)
            assert error == 0 and projected == return_code(candidate, variant)
            if admitted:
                first, second = expectations(candidate, variant)
                counts["admitted"] += 1
                counts["refuted_O1"] += not first
                counts["refuted_O2"] += not second
                ok = eval(predicate, GLOBALS, dict(environment, result_value=projected, result_error=error))
                assert ok == (positive or first and second)
            else:
                counts["outside"] += 1
        result[variant] = counts
    return result


def audit(args):
    """Recompute comparison rather than merely counting accepted cases."""
    evidence = json.loads(args.receipt.read_text())
    procedures = pinned(args, evidence, BENCHMARK + "/POB015-DEFINED-DIVISION-01/check.py")
    executive = pinned(args, evidence, BENCHMARK + "/POB-037-COMMIT-MARKER/audit.py")["execute"]
    oracle = pinned(args, evidence, BENCHMARK + "/composed_oracles.py")["lifetime"]
    ordinary = evidence["ordinary"]
    assert ordinary["admitted"]["admission"] == "published"
    results = {}
    for label, receipt in ordinary.items():
        results[label] = wire_audit(receipt, args.archive / (label + ".bpl"), procedures, executive,
                                    positive=label == "admitted")
        if label == "admitted":
            continue
        assert receipt["admission"] == "VerificationFailed"
        failure, = receipt["failures"]
        witness = failure["evidence"]
        assert witness["status"] == "confirmed-source"
        point = tuple(witness["arguments"][param] for param in ("enabled", "handle", "generation", "live"))
        variant, = receipt["graph"]
        assert point[0] == 1 and witness["observed_outcome"] == {"error": None, "value": return_code(point, variant)}
        assert expectations(point, variant) == ((False, False) if variant == "live_only" else (True, False))
        weaker = ordinary["admitted"]["graph"][variant]
        assert receipt["graph"][variant]["body"] == weaker["body"]
        assert receipt["graph"][variant]["contract"] != weaker["contract"]
    return {"benchmark": corpus(oracle), "audited_native": independent_native(ordinary["admitted"]), "wires": results}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for parameter in ("checkout", "receipt", "archive"):
        parser.add_argument(parameter, type=Path)
    args = parser.parse_args()
    print(json.dumps(audit(args), indent=2, sort_keys=True))
