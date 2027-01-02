"""Independently reconcile exact Boogie jobs, proof witnesses and native POB-027 rows."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy
import subprocess


HERE = Path(__file__).resolve().parent
BASE = json.loads((HERE / "protocol.json").read_bytes())["baseline"]
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
DOMAIN = set(product(range(2), range(3), range(3), range(3)))
GLOBALS = {"__builtins__": {}}


def load(checkout, relative):
    """Use immutable existing restricted readers and executors."""
    path = BENCH + "/" + relative
    exact = subprocess.check_output(["git", "-C", checkout, "show", BASE + ":" + path], timeout=30)
    assert exact == (checkout / path).read_bytes()
    return runpy.run_path(str(checkout / path))


def orientations(point):
    """Use exact mathematical coefficients rather than the implementation's syntax."""
    op, x, y, z = point
    if op == 0:
        total = sum((x, y, z))
        return total, total
    return sum((x, -y, -z)), sum((x, -y, z))


def candidate(point, variant):
    """Compute the independently specified result of each authored candidate."""
    left, right = orientations(point)
    if variant == "alternative" and point[0] == 0:
        return left
    return right + (variant == "mutation")


def clause(reader, header, kind):
    """Extract exact ordinary formula rows at one selected role."""
    return [reader(line.strip()[len(kind) + 1:-1]) for line in header.splitlines()
            if line.strip().startswith(kind + " ")]


def procedure(text, name):
    """Read a selected procedure without confusing it with a similarly named contract."""
    header, remainder = text.split("procedure " + name + "(", 1)[1].split("\n{\n", 1)
    return header, remainder.split("\n}\n", 1)[0]


def bound_procedure(proof, subject):
    """Locate the exact provided and public subject pair in ordinary response."""
    provided, public = (subject["scopes"][scope]["identity"] for scope in ("provided", "public"))
    match, = [binding for binding in proof["checks"] if proof["checks_to_subject"][binding["function"]] == {
        "implementation_hash": subject["implementation"], "provided_contract_hash": provided,
        "required_or_public_contract_hash": public,
    }]
    return match


def wire_subject(proof, text, subject, variant, label, reader, executor):
    """Evaluate exact body and public formulas separately against the finite oracle."""
    check = bound_procedure(proof, subject)
    body_role = "error" if label in ("mutation_full", "wide_body_o1") else "verified"
    public_role = "error" if label == "wide_public" else "verified"
    assert check["body"] == body_role and check["refinement"] == public_role
    records = {run["obligation"]["kind"]: run for run in proof["runs"]
               if run["obligation"]["caller_impl_hash"] == subject["implementation"]}
    assert {kind: row["status"] for kind, row in records.items()} == {
        "body_conformance": "REJECTED" if body_role == "error" else "VERIFIED",
        "public_refinement": "REJECTED" if public_role == "error" else "VERIFIED",
    }
    assert records["public_refinement"]["obligation"]["public_contract_hash"] == subject["scopes"]["public"]["identity"]
    header, body = procedure(text, check["body_procedure"])
    public, refinement = procedure(text, check["refinement_procedure"])
    body_guards, public_guards = (clause(reader["formula"], part, "requires") for part in (header, public))
    filled = [line.strip() for line in refinement.splitlines()]
    bridge, = [line.removeprefix('assert {:msg "provider strengthens public preconditions"} ')[:-1]
               for line in filled if line.startswith('assert {:msg "provider strengthens public preconditions"} ')]
    bridge = reader["formula"](bridge)
    actual_goal, = [line.strip()[8:-1] for line in header.splitlines()
                    if line.strip().startswith("ensures ") and "result_error == 0" in line]
    assert refinement.count(actual_goal) == 2
    target = reader["formula"](actual_goal)
    instructions = reader["statements"](body)
    body_domain_widened = label == "wide_body_o1"
    public_domain_widened = label in ("wide_body_o1", "wide_public")
    equality = label != "wide_body_o1" and (label != "accepted" or variant != "mutation")
    for point in product(range(-1, 3), *([range(-1, 4)] * 3)):
        operands = {f"arg_{index}": value for index, value in enumerate(point)}
        provided_admission = point in DOMAIN and (point[0] == 0 or body_domain_widened)
        public_admission = point in DOMAIN and (point[0] == 0 or public_domain_widened)
        assert provided_admission == all(eval(formula, GLOBALS, operands) for formula in body_guards)
        assert public_admission == all(eval(formula, GLOBALS, operands) for formula in public_guards)
        assert provided_admission == eval(bridge, GLOBALS, operands)
    mismatches, body_failures, public_failures = 0, 0, 0
    for point in sorted(DOMAIN):
        operands = {f"arg_{index}": value for index, value in enumerate(point)}
        left, right = orientations(point)
        for possible, error in product(range(-5, 9), (0, 1)):
            actual = eval(target, GLOBALS, dict(operands, result_value=possible, result_error=error))
            assert actual == (error == 0 and left == right and (not equality or possible == left))
        actual, error = executor(instructions, point)
        assert (actual, error) == (candidate(point, variant), 0)
        covered = point[0] == 0 or body_domain_widened
        if covered:
            mismatches += actual != left
            body_failures += not (left == right and (not equality or actual == left))
        public_failures += (point[0] == 1 and public_domain_widened and not body_domain_widened)
    assert body_failures == {"mutation_full": 27, "wide_body_o1": 18}.get(label, 0)
    assert public_failures == (27 if label == "wide_public" else 0)
    return {"admitted_domain": 54 if body_domain_widened else 27,
            "relation_failures": body_failures, "left_value_differences_in_provider_domain": mismatches,
            "provider_admission_failures_for_public_inputs": public_failures,
            "provided_role": body_role, "public_role": public_role}


def witness(row, label):
    """Validate what the ordinary witness establishes, including failure polarity."""
    failures = row["evidence"]["failures"]
    if label == "accepted":
        assert not failures
        return None
    failure, = failures
    proof = failure["evidence"]
    point = tuple(proof["arguments"][name] for name in ("op", "x", "y", "z"))
    assert point in DOMAIN
    left, right = orientations(point)
    if label == "wide_public":
        assert proof["status"] == "confirmed-contract" and failure["kind"] == "provider-precondition"
        assert point[0] == 1
        return {"point": point, "kind": failure["kind"], "groupings_agree": left == right}
    assert proof["status"] == "confirmed-source" and failure["kind"] == "body-postcondition"
    outcome = proof["observed_outcome"]
    assert outcome["error"] is None and outcome["value"] == right + (label == "mutation_full")
    assert left == right if label == "mutation_full" else left != right
    return {"point": point, "kind": failure["kind"], "left": left, "right": right, "actual": outcome["value"]}


def audit(args):
    """Check exact recorded body and native behavior against the registered scope."""
    reader = load(args.checkout, "POB015-DEFINED-DIVISION-01/check.py")
    executor = load(args.checkout, "POB-037-COMMIT-MARKER/audit.py")["execute"]
    raw = json.loads(args.receipt.read_bytes())
    proofs = {}
    for label, row in raw["proof"].items():
        proof = row["evidence"]
        wire = (args.wire / (label + ".bpl")).read_bytes()
        assert sha256(wire).hexdigest() == proof["wire_sha256"]
        assert row["gate"] == ("published" if label == "accepted" else "VerificationFailed")
        assert proof["status"] == ("VERIFIED" if label == "accepted" else "REJECTED")
        graph = row["expected_scope"]
        roles = {subject: wire_subject(proof, wire.decode(), scope, subject, label, reader, executor)
                 for subject, scope in graph.items()}
        proofs[label] = {"roles": roles, "witness": witness(row, label)}
    accepted = raw["proof"]["accepted"]["expected_scope"]
    mutant = raw["proof"]["mutation_full"]["expected_scope"]["mutation"]
    assert accepted["mutation"]["canonicalBody"] == mutant["canonicalBody"]
    assert accepted["mutation"]["scopes"]["provided"]["identity"] != mutant["scopes"]["provided"]["identity"]
    body, public = (raw["proof"][label]["expected_scope"]["reference"] for label in ("wide_body_o1", "wide_public"))
    assert body["canonicalBody"] == public["canonicalBody"] == accepted["reference"]["canonicalBody"]
    assert public["scopes"]["provided"]["identity"] == accepted["reference"]["scopes"]["provided"]["identity"]
    assert public["scopes"]["public"]["identity"] != public["scopes"]["provided"]["identity"]

    modes = {}
    for mode, observation in raw["native"].items():
        assert observation["status"] == "unchecked"
        profiles = {}
        for variant, rows in observation["rows"].items():
            values = {tuple(row[:-1]): row[-1] for row in rows}
            assert len(rows) == len(values) and values.keys() == DOMAIN
            assert all(value == candidate(point, variant) for point, value in values.items())
            profiles[variant] = {
                "admitted": 27, "outside": 27,
                "O1_disagree_outside": sum(orientations(point)[0] != orientations(point)[1]
                                          for point in values if point[0] == 1),
                "O2_disagree_admitted": sum(orientations(point)[0] != result
                                            for point, result in values.items() if point[0] == 0),
                "O2_disagree_outside": sum(orientations(point)[0] != result
                                           for point, result in values.items() if point[0] == 1),
            }
        modes[mode] = profiles
    return {"proofs": proofs, "native": modes}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "receipt", "wire"):
        parser.add_argument(name, type=Path)
    print(json.dumps(audit(parser.parse_args()), sort_keys=True, indent=2))
