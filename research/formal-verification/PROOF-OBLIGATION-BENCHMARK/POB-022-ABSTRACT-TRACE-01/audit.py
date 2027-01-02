"""Independently check the exact POB-022 lowered calls and observations."""

import argparse
from gzip import decompress
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
BASE = json.loads((HERE / "protocol.json").read_bytes())["baseline"]
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
GLOBALS = {"__builtins__": {}}
CALL = re.compile(r"call (tmp_\d+), (tmp_\d+) := (required_body_function_[a-f0-9]{64})\((arg_0), (arg_[12])\);")
PRE = re.compile(r'assert \{:msg "callee public precondition: (function_[a-f0-9]{64})"\} (.+);')
CALL_ERROR = re.compile(r"if \((tmp_\d+) != 0\) \{ result_error := (tmp_\d+); return; \}")


def read(path):
    material = path.read_bytes()
    return json.loads(decompress(material) if path.suffix == ".gz" else material)


def helper(checkout, name):
    path = f"{BENCH}/{name}"
    stored = checkout / path
    exact = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])
    assert exact == stored.read_bytes()
    return runpy.run_path(str(stored))


def selected_proc(wire, procedure):
    body = wire.split(f"procedure {procedure}(", 1)[1].split("\nprocedure ", 1)[0]
    header, marker, statements = body.partition("\n{\n")
    return header, statements.split("\n}\n", 1)[0] if marker else ""


def clauses(header, kind):
    return [line.strip()[len(kind) + 1:-1] for line in header.splitlines() if line.strip().startswith(kind + " ")]


def bindings(values):
    return {f"arg_{idx}": value for idx, value in enumerate(values)}


def eval_guard(code, values):
    return all(eval(predicate, GLOBALS, bindings(values)) for predicate in code)


def extract_calls(statements, values):
    """Replace only the two pure call outcomes after checking the exact saved operand positions."""
    name, inputs, assertions, errors, body = [], [], [], [], []
    for line in statements.splitlines():
        line = line.strip()
        if match := CALL.fullmatch(line):
            slot, error, callee, public, label = match.groups()
            value = values[len(name)]
            name.append(callee)
            inputs.append((public, label))
            errors.append(error)
            body.extend([f"{slot} := {value};", f"{error} := 0;"])
        elif match := PRE.fullmatch(line):
            assertions.append(match.groups())
        elif match := CALL_ERROR.fullmatch(line):
            assert len(errors) == len(name) and match.groups() == (errors[-1], errors[-1]), line
        else:
            body.append(line)
    assert len(name) == 2 and name[0] == name[1]
    assert [f"required_body_{symbol}" for symbol, _ in assertions] == name
    assert inputs == [("arg_0", "arg_1"), ("arg_0", "arg_2")]
    return name[0], [predicate for _, predicate in assertions], "\n".join(body)


def decoded(value):
    left, right = divmod(value, 16)
    return divmod(left, 4), divmod(right, 4)


def check_case(name, case, wire, formula, statements, execute):
    """Reconstruct exact call outcomes and test the oracle's full pair property."""
    ids = case["subject"]["ids"]
    aliases = case["proof"]["identities"]
    checked, = [row for row in case["proof"]["checks"] if aliases[row["function"]]["implementation_hash"] == ids["pair"]]
    caller_header, lowered = selected_proc(wire, checked["body_procedure"])
    refinement_header, refinement = selected_proc(wire, checked["refinement_procedure"])
    reqs = clauses(caller_header, "requires")
    assert reqs == clauses(refinement_header, "requires")
    postcondition, = [predicate for predicate in clauses(caller_header, "ensures") if "result_error == 0" in predicate]
    assert refinement.count(postcondition) == 2
    caller_gate = [formula(predicate) for predicate in reqs]
    outcome = formula(postcondition)
    pure, preconditions, _ = extract_calls(lowered, (0, 0))
    assert aliases[pure.removeprefix("required_body_")]["implementation_hash"] == ids["provider"]
    assert aliases[pure.removeprefix("required_body_")]["required_or_public_contract_hash"] == ids["required"]
    required_header, _ = selected_proc(wire, pure)
    provider_header, provider_code = selected_proc(wire, pure.removeprefix("required_"))
    provider_ops = statements(provider_code)
    required_tests = [formula(predicate) for predicate in clauses(required_header, "requires")]
    provider_tests = [formula(predicate) for predicate in clauses(provider_header, "requires")]
    needed, = [formula(predicate) for predicate in clauses(required_header, "ensures") if "result_error == 0" in predicate]
    actual, = [formula(predicate) for predicate in clauses(provider_header, "ensures") if "result_error == 0" in predicate]
    for p, x, y in product(range(-1, 3), repeat=3):
        assert eval_guard(caller_gate, (p, x, y)) == all(bit in (0, 1) for bit in (p, x, y))
        assert eval_guard(required_tests, (p, x)) == eval_guard(provider_tests, (p, x)) == (p in (0, 1) and x in (0, 1))
        first, second = (formula(predicate) for predicate in preconditions)
        assert eval(first, GLOBALS, bindings((p, x, y))) == eval_guard(required_tests, (p, x))
        assert eval(second, GLOBALS, bindings((p, x, y))) == eval_guard(required_tests, (p, y))
    for p, label in product((0, 1), repeat=2):
        expected = 4 * p + 2 + (label if name in ("mutation", "public_only") else 0)
        for value, error in product(range(16), (0, 1)):
            supplied = dict(bindings((p, label)), result_value=value, result_error=error)
            allowed = {4 * p + 2, 4 * p + 3} if name == "weak_pin" else {expected}
            assert eval(needed, GLOBALS, supplied) == (error == 0 and value in allowed)
            assert eval(actual, GLOBALS, supplied) == (error == 0 and value == expected)
        assert execute(provider_ops, (p, label)) == (expected, 0)
    evaluated = []
    abstract_traces, abstract_faults, observed_full_faults, observed_inequalities = 0, 0, 0, 0
    for input_case in case["oracle"]:
        values = tuple(input_case["input"])
        p, x, y = values
        for tag, error in product(range(128), (0, 1)):
            both = decoded(tag)
            legal = all(value == p and steps in (2, 3) for value, steps in both)
            exact = both == ((p, 2), (p, 2))
            expected = error == 0 and (legal if name == "public_only" else exact)
            assert eval(outcome, GLOBALS, dict(bindings(values), result_value=tag, result_error=error)) == expected
        observed = [execute(provider_ops, (p, label))[0] for label in (x, y)]
        alternatives = [(4 * p + 2, 4 * p + 3)] * 2 if name == "weak_pin" else [(entry,) for entry in observed]
        for possible in product(*alternatives):
            _, _, body = extract_calls(lowered, possible)
            result, error = execute(statements(body), values)
            assert (result, error) == (16 * possible[0] + possible[1], 0)
            traces = decoded(result)
            correct = (traces[0][0] == traces[1][0] == p if name == "public_only" else traces == ((p, 2), (p, 2)))
            assert eval(outcome, GLOBALS, dict(bindings(values), result_value=result, result_error=error)) == correct
            abstract_traces += 1
            abstract_faults += not correct
            if list(possible) == observed:
                assert [list(trace) for trace in traces] == [input_case["left"], input_case["right"]]
                assert input_case["full"] == (traces == ((p, 2), (p, 2)))
                assert input_case["equal"] == (traces[0] == traces[1])
                observed_full_faults += not input_case["full"]
                observed_inequalities += not input_case["equal"]
                evaluated.append([*values, result])
    if case["native"]:
        assert all(mode["status"] == "unchecked" and mode["rows"] == evaluated for mode in case["native"].values())
    assert (case["gate"] == "published") == (abstract_faults == 0)
    return {"ordinary": case["proof"]["status"], "gate": case["gate"], "source_cases": len(evaluated),
            "actual_failed_pob_observations": observed_full_faults, "actual_unequal_pairs": observed_inequalities,
            "abstract_traces": abstract_traces, "abstract_failed_claim": abstract_faults,
            "native_calls": sum(len(mode["rows"]) for mode in (case["native"] or {}).values())}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("checkout", "first", "second", "wires"):
        parser.add_argument(label, type=Path)
    args = parser.parse_args()
    first, second = read(args.first), read(args.second)
    artifact_equality = {}
    for name, profile in first["profiles"].items():
        artifact_equality[name] = {
            mode: row.pop("elf_sha256") == second["profiles"][name]["native"][mode].pop("elf_sha256")
            for mode, row in (profile["native"] or {}).items()
        }
    assert first == second
    wires = read(args.wires)
    assert all(sha256(value.encode()).hexdigest() + ".bpl" == key for key, value in wires.items())
    used = {case["proof"]["boogie_source_sha256"] + ".bpl" for case in first["profiles"].values()}
    assert used == wires.keys()
    parse = helper(args.checkout, "POB015-DEFINED-DIVISION-01/check.py")
    evaluate = helper(args.checkout, "POB-037-COMMIT-MARKER/audit.py")["execute"]
    cases = {name: check_case(name, record, wires[record["proof"]["boogie_source_sha256"] + ".bpl"],
                              parse["formula"], parse["statements"], evaluate)
             for name, record in first["profiles"].items()}
    print(json.dumps({"profiles": cases, "native_elf_agreement": artifact_equality}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
