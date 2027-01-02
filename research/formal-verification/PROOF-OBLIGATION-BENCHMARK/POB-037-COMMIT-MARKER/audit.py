"""Audit exact Boogie projections and the independently reopened SQLite histories."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy

ROOT = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
EMPTY_GLOBALS = {"__builtins__": {}}
VARIANTS = {"reference": "reference", "alternative": "committed_log", "mutation": "prepared_only"}


def decode(header, predicate, parser, prefix):
    """Extract only exact requirements or guarantees for this captured procedure."""
    lines = [line.strip() for line in header.splitlines() if line.strip().startswith(prefix + " ")]
    return [parser(line[len(prefix) + 1:-1]) for line in lines if predicate in line]


def execute(statements, values):
    """Evaluate the small captured Boogie transition over the finite roster."""
    bindings = {f"arg_{index}": value for index, value in enumerate(values)}
    active = [True]
    for operation, expression in statements:
        if operation == "if":
            active.append(active[-1] and eval(expression, EMPTY_GLOBALS, bindings))
        elif operation == "else":
            active[-1] = active[-2] and not active[-1]
        elif operation == "end":
            active.pop()
        elif active[-1]:
            if operation == "set":
                target, source = expression
                bindings[target] = eval(source, EMPTY_GLOBALS, bindings)
            elif operation == "overflow-if":
                assert not eval(expression, EMPTY_GLOBALS, bindings)
            elif operation == "return;":
                return bindings["result_value"], bindings["result_error"]
            else:
                raise AssertionError(("fell through", values))
    raise AssertionError(("no result", values))


def expected(flag, before, cut, variant):
    """Express the benchmark's direct expected phase predicates."""
    commit = flag == 1 and cut == 2
    next_value = before + 1
    if variant == "prepared_only":
        recovered = before if cut == 0 else next_value
    else:
        recovered = next_value if commit else before
    return int(commit), recovered


def storage_audit(rows):
    """Reconstruct every durable row and commit history independently of SQL statements."""
    points = {}
    for row in rows:
        flag, prior, cut = row["input"]
        assert row["writer_exit"] == 40 + cut and row["read_only_sqlite"]["integrity"] == "ok"
        state = row["read_only_sqlite"]
        marker, visible = expected(flag, prior, cut, "reference")
        assert state["visible"] == [marker, visible]
        assert state["prepared"] == ([prior + 1] if cut else None)
        assert state["commits"] == ([[0, prior], [1, prior + 1]] if marker else [[0, prior]])
        for variant in VARIANTS.values():
            assert state["recovered"][variant] == expected(flag, prior, cut, variant)[1]
        points[(flag, prior, cut)] = state
    assert set(points) == set(product((0, 1), range(3), range(3)))
    return points


def audit_wire(receipt, subjects, text, points, tools, *, refused=False):
    """Tie current roles and finite output behavior to the submitted procedure source."""
    assert sha256(text.encode()).hexdigest() == receipt["wire_sha256"]
    result = {}
    for variant, subject in subjects.items():
        check, = [record for record in receipt["checks"] if receipt["checks_to_subject"][
            record["function"]]["implementation_hash"] == subject["implementation"]]
        assert check["refinement"] == "verified"
        assert check["body"] == ("error" if refused else "verified")
        body_header, body = text.split("procedure " + check["body_procedure"] + "(", 1)[1].split("\n{\n", 1)
        code = tools["statements"](body.split("\n}\n", 1)[0])
        header, refinement = text.split("procedure " + check["refinement_procedure"] + "(", 1)[1].split("\n{\n", 1)
        guarantee, = [line.strip()[8:-1] for line in body_header.splitlines()
                      if line.strip().startswith("ensures ") and "result_error == 0" in line]
        assert refinement.split("\n}\n", 1)[0].count(guarantee) == 2
        assert [line for line in body_header.splitlines() if line.strip().startswith("requires ")] == [
            line for line in header.splitlines() if line.strip().startswith("requires ")
        ]
        gate = decode(body_header, "arg_", tools["formula"], "requires")
        predicate = tools["formula"](guarantee)
        full = variant != "prepared_only" or refused
        assert ("result_value == (arg_1 + 5)" in guarantee) is full
        assert "result_value >= 4" in guarantee and "result_value < 4" in guarantee
        mismatches = []
        for inputs, observed in points.items():
            flag, prior, cut = inputs
            args = {f"arg_{index}": word for index, word in enumerate(inputs)}
            assert all(eval(rule, EMPTY_GLOBALS, args) for rule in gate) == bool(flag)
            actual, error = execute(code, inputs)
            assert error == 0
            assert divmod(actual, 4) == (observed["visible"][0], observed["recovered"][variant])
            if flag:
                passed = eval(predicate, EMPTY_GLOBALS, dict(args, result_value=actual, result_error=error))
                assert passed == (not refused or cut != 1)
                if not passed:
                    mismatches.append({"input": inputs, "observed": actual, "expected": prior})
        result[variant] = {"admitted": 9, "outside": 9, "mismatches": mismatches,
                           "ordinary_roles": {"body": check["body"], "refinement": check["refinement"]}}
    return result


def audit(args):
    """Compare exact native results, the finite historical oracle and ordinary proof outcomes."""
    data = json.loads(args.evidence.read_text())
    fixture = f"{ROOT}/composed_oracles.py"
    decoder = f"{ROOT}/POB015-DEFINED-DIVISION-01/check.py"
    for path in (fixture, decoder):
        assert sha256((args.checkout / path).read_bytes()).hexdigest() == data["sources"][path]
    oracle = runpy.run_path(str(args.checkout / fixture))["durable_recovery"]
    tools = runpy.run_path(str(args.checkout / decoder))
    points = storage_audit(data["storage"])
    corpus = []
    for legacy, variant in VARIANTS.items():
        for (flag, old, cut), admitted, first, second in oracle(legacy):
            marker, value = expected(flag, old, cut, variant)
            assert (admitted, first, second) == (flag, marker == int(cut == 2), value == old + int(cut == 2))
            corpus.append({"variant": variant, "input": [flag, old, cut], "admitted": admitted,
                           "O1": first, "O2": second})
    proof = data["ordinary"]
    assert proof["refused_publication"] == "VerificationFailed" and proof["rejected"]["status"] == "REJECTED"
    assert proof["admitted"]["status"] == "VERIFIED"
    failure, = proof["rejected"]["failures"]
    source = failure["evidence"]
    assert source["status"] == "confirmed-source"
    values = source["arguments"]
    assert values["durable"] == 1 and values["cut"] == 1
    assert source["observed_outcome"] == {"error": None, "value": values["prior"] + 1}
    native_rows = {}
    for name, observations in proof["native"]["abi_calls"].items():
        native_rows[name] = []
        for row in observations:
            inputs = tuple(row["input"])
            marker, value = divmod(row["output"], 4)
            assert [marker, value] == [points[inputs]["visible"][0], points[inputs]["recovered"][name]]
            native_rows[name].append({"input": inputs, "marker": marker, "value": value})
        assert len(native_rows[name]) == 18
    return {"historical_finite": corpus, "native": native_rows,
            "admitted_wire": audit_wire(proof["admitted"], proof["graphs"]["admitted"],
                                        (args.archive / "admitted.bpl").read_text(), points, tools),
            "refused_wire": audit_wire(proof["rejected"], proof["graphs"]["refused"],
                                       (args.archive / "refused.bpl").read_text(), points, tools, refused=True)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for parameter in ("checkout", "evidence", "archive"):
        parser.add_argument(parameter, type=Path)
    args = parser.parse_args()
    print(json.dumps(audit(args), indent=2, sort_keys=True))
