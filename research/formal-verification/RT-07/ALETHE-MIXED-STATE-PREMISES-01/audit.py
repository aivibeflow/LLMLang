"""Independently ground the mixed state query and replay exact Carcara premise controls."""

import argparse
from base64 import b64decode
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
PRIOR = "research/formal-verification/RT-07/ALETHE-CONSTRUCTION-PREMISES-01/run.py"
PROOF = HERE / "candidate.alethe"


def unwrap(wire, parse):
    """Require the selected declaration types and retain only actual assumptions."""
    logic, *parts = parse(wire)
    assert logic == ["set-logic", "QF_LIA"] and parts[-2:] == [["check-sat"], ["exit"]]
    assert [row for row in parts if row[0] == "declare-const"] == [
        ["declare-const", "arg_0", "Int"], ["declare-const", "arg_1", "Bool"], ["declare-const", "arg_2", "Bool"]]
    assert all(row[0] in ("declare-const", "assert") for row in parts[:-2])
    return [row[1] for row in parts if row[0] == "assert"]


def evaluate(term, model):
    """Give integer and Boolean variables independent runtime types in this finite reader."""
    if isinstance(term, str):
        return int(term) if term.isdecimal() else model[term]
    op, *args = term
    matched = [evaluate(arg, model) for arg in args]
    match op, matched:
        case "-", [value]:
            assert type(value) is int
            return -value
        case ">=" | "<=", [left, right]:
            assert type(left) is type(right) is int
            return left >= right if op == ">=" else left <= right
        case "=", [left, right]:
            assert type(left) is type(right) is bool
            return left == right
        case "and", [left, right]:
            assert type(left) is type(right) is bool
            return left and right
        case "not", [value]:
            assert type(value) is bool
            return not value
        case _:
            raise ValueError(term)


def ground(subject, parse):
    """Compare every typed case to original field bindings and stored relation."""
    query = unwrap(subject["query"], parse)
    signed = subject["parameters"]["amount"] == "I8"
    lower, upper = (-128, 128) if signed else (0, 256)
    mapping = subject["bindings"]
    rejected = 0
    for amount, flag, spare in product(range(lower, upper), (False, True), (False, True)):
        state = {"amount": amount, "flag": flag, "spare": spare}
        confirmation = state[mapping["confirmed"]]
        observed = (flag != confirmation) or (amount < 0)
        model = dict(zip(("arg_0", "arg_1", "arg_2"), (amount, flag, spare), strict=True))
        parsed = all(evaluate(term, model) for term in query)
        assert observed == parsed, (subject["source"], model, parsed)
        rejected += int(parsed)
    return {"assignments": (upper - lower) * 4, "violations": rejected}


def replace_once(wire, wanted, control):
    assert wire.count(wanted) == 1, wanted
    return wire.replace(wanted, control, 1)


def check(carcara, work, name, wire, proof):
    query, candidate = work / "query.smt2", work / "proof.alethe"
    query.write_text(wire)
    candidate.write_bytes(proof)
    output = subprocess.run([carcara, "check", candidate.name, query.name], cwd=work,
                            text=True, capture_output=True, timeout=10)
    positive = name in ("original", "upper_omitted")
    assert output.returncode == int(not positive) and output.stdout.strip() == ("valid" if positive else "invalid")
    return {"query": wire, "proof_sha256": sha256(proof).hexdigest(), "checker_stdout": output.stdout.strip(),
            "checker_stderr": output.stderr, "exit": output.returncode}


def controls(carcara, parse, wire, controls):
    """Use fixed proof bytes and replace one premise at a time outside the ordinary route."""
    candidate = PROOF.read_bytes()
    lower = "(assert (>= arg_0 0))\n"
    upper = "(assert (<= arg_0 255))\n"
    negated = "(assert (not (and (= arg_1 arg_1) (>= arg_0 0))))\n"
    cases = {
        "original": (wire, candidate, None),
        "lower_omitted": (replace_once(wire, lower, ""), candidate, (-1, True, True)),
        "boolean_copy_withheld": (replace_once(wire, "(= arg_1 arg_1)", "(= arg_1 arg_2)"),
                                  candidate, (0, True, False)),
        "upper_omitted": (replace_once(wire, upper, ""), candidate, None),
        "goal_omitted": (replace_once(wire, negated, ""), candidate, (0, True, True)),
        "wrong_polarity": (replace_once(wire, negated, "(assert (and (= arg_1 arg_1) (>= arg_0 0)))\n"),
                           candidate, (0, True, True)),
        "truncated": (wire, b"".join(candidate.splitlines(keepends=True)[:-1]), None),
        "malformed": (wire, candidate.rstrip()[:-1], None),
    }
    assert cases["boolean_copy_withheld"][0] == controls["different_bool"]["subject"]["query"]
    outcomes = {}
    with TemporaryDirectory(prefix="mixed-state-independent-") as directory:
        for label, (scope, proof, witness) in cases.items():
            outcome = check(carcara, Path(directory), label, scope, proof)
            if witness is not None:
                model = dict(zip(("arg_0", "arg_1", "arg_2"), witness, strict=True))
                assert all(evaluate(term, model) for term in unwrap(scope, parse))
                outcome["independent_model"] = model
            outcomes[label] = outcome
    return outcomes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("checkout", "evidence", "carcara"):
        parser.add_argument(label, type=Path)
    args = parser.parse_args()
    prior = args.checkout / PRIOR
    pinned = subprocess.check_output(["git", "-C", args.checkout, "show", f'{PLAN["baseline"]}:{PRIOR}'])
    assert pinned == prior.read_bytes()
    parse = runpy.run_path(str(prior))["sexp"]
    receipt = json.loads(args.evidence.read_bytes())
    assert sha256(args.carcara.read_bytes()).hexdigest() == receipt["tools"]["carcara"]
    current = receipt["ordinary_controls"]
    assert current["computed_amount"]["gate"] == "VerificationFailed" and not current["computed_amount"]["checks"]
    positive = receipt["supplied"]["subject"]
    tested = {"reference": ground(positive, parse), **{label: ground(current[label]["subject"], parse)
                                                      for label in ("different_bool", "signed_amount")}}
    assert tested == {name: {"assignments": 1024, "violations": 0 if name == "reference" else 512}
                      for name in tested}
    calls = receipt["checker_calls"]
    holes = [b64decode(check["proof_base64"], validate=True).count(b":rule hole") for check in calls["automatic"]]
    assert holes == [2, 2]
    assert [row["stdout"] for row in calls["automatic"]] == ["holey", "holey"]
    assert [row["stdout"] for row in calls["supplied"]] == ["valid", "valid"]
    assert [row["stdout"] for row in calls["cold"]] == ["valid"]
    assert not receipt["cold"]["solver_check"] and receipt["cold"]["certificate_rechecked"]
    assert receipt["automatic"]["checks"][0]["solver_check"] and not receipt["automatic"]["checks"][0].get("checked_certificate")
    result = {"grounded": tested, "automatic_export_hole_steps": holes,
              "detached": controls(args.carcara, parse, positive["query"], current)}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
