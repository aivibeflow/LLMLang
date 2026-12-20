"""Audit exact ordinary proof roles, emitted modular calls and finite public observations."""

import argparse
from gzip import decompress
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import runpy


BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
DECODER = BENCH + "/POB015-DEFINED-DIVISION-01/check.py"
EXACT = {(*values, 0) for values in product(range(3), repeat=3)}
GLOBALS = {"__builtins__": {}}


def capture(root, name):
    """Bind the exact bytes submitted to each named backend."""
    path = root / name
    material = path.read_bytes() if path.exists() else decompress(path.with_name(name + ".gz").read_bytes())
    assert sha256(material).hexdigest() == path.stem
    return material


def procedure(source, name):
    """Get the exact named emitted procedure and its statements."""
    header, body = source.split(f"procedure {name}(", 1)[1].split("\n{\n", 1)
    return header, body.split("\n}\n", 1)[0]


def clauses(header, kind):
    """Read a bounded fragment of the emitted Boogie header."""
    return [line[len(kind) + 1:-1] for text in header.splitlines()
            if (line := text.strip()).startswith(kind + " ")]


def evaluate(body, initial, formula, callee=None):
    """Interpret the exact captured scalar result and declared modular call steps."""
    def value(expr):
        return eval(formula(expr), GLOBALS, env)

    env = {f"arg_{index}": number for index, number in enumerate(initial)}
    assertions, calls = [], []
    for text in body.splitlines():
        line = text.strip()
        if not line or re.fullmatch(r"var tmp_\d+: int;", line):
            continue
        if match := re.fullmatch(r'assert \{:msg "callee public precondition: (\w+)"\} (.+);', line):
            assert match[1] == callee[0]
            allowed = bool(value(match[2]))
            assertions.append(allowed)
            if not allowed:
                return None, assertions, calls
        elif match := re.fullmatch(r"call (tmp_\d+), (tmp_\d+) := required_body_(\w+)\((.+)\);", line):
            assert match[3] == callee[0] and len(assertions) == len(calls) + 1
            operands = tuple(value(arg) for arg in match[4].split(", "))
            calls.append(operands)
            value_out, tests, nested = evaluate(callee[1], operands, formula)
            assert not nested and not tests
            env[match[1]], env[match[2]] = value_out
        elif match := re.fullmatch(r"if \((.+)\) \{ result_error := (.+); return; \}", line):
            if value(match[1]):
                return (env["result_value"], value(match[2])), assertions, calls
        elif match := re.fullmatch(r"(\w+) := (.+);", line):
            env[match[1]] = value(match[2])
        elif line == "return;":
            return (env["result_value"], env["result_error"]), assertions, calls
        else:
            raise AssertionError(line)
    raise AssertionError("missing return")


def admission(raw, label, archive, formula):
    """Recompute the precise restricted/widened domain and modular call behavior."""
    matched = label == "pair"
    report = raw["report"]
    assert report["status"] == ("VERIFIED" if matched else "REJECTED")
    assert raw["gate"] == ("published" if matched else "VerificationFailed")
    assert bool(raw["snapshot"]) == matched
    source = capture(archive, report["boogie_source_sha256"] + ".bpl").decode()
    subjects = raw["subjects"]
    claimed = subjects["pair"]
    has_projection = "projection" in subjects
    checks, names = {}, {}
    for name, subject in subjects.items():
        check, = [check for check in report["checks"]
                  if report["identities"][check["function"]]["implementation_hash"] == subject["implementation"]]
        alias = report["identities"][check["function"]]
        assert alias["provided_contract_hash"] == alias["required_or_public_contract_hash"] == subject["contract"]
        checks[name] = procedure(source, check["body_procedure"])
        names[name] = check["function"]
    roles = {(row["obligation"]["kind"], row["obligation"]["caller_impl_hash"]): row["status"] for row in raw["runs"]}
    wanted = "VERIFIED" if matched else "REJECTED"
    assert roles[("body_conformance", claimed["implementation"])] == wanted
    assert roles[("public_refinement", claimed["implementation"])] == "VERIFIED"
    if has_projection:
        projection = subjects["projection"]
        assert report["calls"] == [{"callee_impl_hash": projection["implementation"],
                                    "caller_impl_hash": claimed["implementation"],
                                    "required_contract_hash": projection["contract"]}]
        assert roles[("body_conformance", projection["implementation"])] == "VERIFIED"
        assert roles[("call_compatibility", claimed["implementation"])] == wanted
        expected_pins = [row["obligation"]["caller_required_contract_hash"] for row in raw["runs"]
                         if row["obligation"]["kind"] == "call_compatibility"]
        assert expected_pins == [projection["contract"]]
        provider_header, provider_body = checks["projection"]
        provider_requires = clauses(provider_header, "requires")
        require_source = source.split("procedure required_body_" + names["projection"] + "(", 1)[1]
        require_source = require_source.split("\nprocedure ", 1)[0]
        assert provider_requires == clauses(require_source, "requires")
        assert clauses(provider_header, "ensures") == clauses(require_source, "ensures")
        for p, q, bit in product(range(-1, 4), range(-1, 4), range(-1, 3)):
            env = {f"arg_{index}": value for index, value in enumerate((p, q, bit))}
            inside = all(eval(formula(rule), GLOBALS, env) for rule in provider_requires)
            assert inside == (p in range(3) and q in range(3) and bit == 0)
            if inside:
                observed, assertions, calls = evaluate(provider_body, (p, q, bit), formula)
                assert observed == (p, 0) and not assertions and not calls
        callee = names["projection"], provider_body
    else:
        assert report["calls"] == []
        callee = None
    header, body = checks["pair"]
    requires = [formula(rule) for rule in clauses(header, "requires")]
    ensures = [formula(rule) for rule in clauses(header, "ensures")]
    successes, precondition_refusals = {}, set()
    for inputs in product(range(-1, 4), range(-1, 4), range(-1, 4), range(-1, 3)):
        p, left, right, flag = inputs
        env = {f"arg_{index}": value for index, value in enumerate(inputs)}
        admits = all(eval(rule, GLOBALS, env) for rule in requires)
        assert admits == (inputs in EXACT or label == "widened" and (*inputs[:3], 0) in EXACT and flag == 1)
        if not admits:
            continue
        observed, assertions, calls = evaluate(body, inputs, formula, callee)
        if flag == 1:
            assert assertions == [False] and observed is None and not calls
            precondition_refusals.add(inputs)
            continue
        if has_projection:
            assert assertions == [True, True] and calls == [(p, left, 0), (p, right, 0)]
        code, error = observed
        assert error == 0
        assert all(eval(rule, GLOBALS, dict(env, result_value=code, result_error=error)) for rule in ensures) == (
            divmod(code, 4) == (p, p))
        assert divmod(code, 4) == ((p, p) if has_projection else (0, 0))
        successes[inputs] = code
    assert successes.keys() == EXACT
    witness = None
    if not matched:
        failure, = raw["failures"]
        details = failure["evidence"]
        assert details["status"] == "confirmed-source"
        inputs = tuple(details["arguments"][name] for name in ("public_value", "left_marker", "right_marker", "read_granted"))
        assert details["observed_outcome"]["error"] is None
        if label == "widened":
            assert inputs in precondition_refusals and details["kind"] == "callee-precondition"
            assert details["invalid_call"]["callee"] == names["projection"]
        else:
            assert details["kind"] == "body-postcondition"
            assert inputs in EXACT and details["observed_outcome"]["value"] == successes[inputs] == 0 and inputs[0] != 0
        witness = {"arguments": inputs, "kind": details["kind"]}
    return successes, witness, len(precondition_refusals)


def audit(args):
    """Cross-check persisted proof and ABI subject identities against the full roster."""
    contents = args.receipt.read_bytes()
    raw = json.loads(decompress(contents) if args.receipt.suffix == ".gz" else contents)
    for name in raw["wire"]:
        capture(args.archive, name)
    assert sha256((args.checkout / DECODER).read_bytes()).hexdigest() == raw["sources"][DECODER]
    formula = runpy.run_path(str(args.checkout / DECODER))["formula"]
    claims = raw["claims"]
    summary = {label: admission(claims[label], label, args.archive, formula) for label in ("pair", "constant", "widened")}
    assert claims["widened"]["subjects"]["pair"]["body"] == claims["pair"]["subjects"]["pair"]["body"]
    assert claims["plain_constant"]["report"]["status"] == "NO_OBLIGATIONS"
    assert claims["constant"]["subjects"]["pair"]["body"] == claims["plain_constant"]["subjects"]["pair"]["body"]
    modes = {}
    for level, variants in raw["native"].items():
        modes[level] = {}
        for name, row in variants.items():
            assert row["status"] == "unchecked" and row["snapshot"] == claims[name]["snapshot"]
            records = {tuple(values): code for *values, code in row["rows"]}
            assert len(records) == len(row["rows"]) == len(EXACT)
            assert records == summary["pair" if name == "pair" else "constant"][0]
            pairs = {values: divmod(code, 4) for values, code in records.items()}
            modes[level][name] = {"rows": len(records), "equal_outputs": sum(a == b for a, b in pairs.values()),
                                  "matches_public": sum(out == (values[0],) * 2 for values, out in pairs.items())}
    assert modes["O0"] == modes["O3"]
    return {"ordinary": {label: {"no_read_rows": len(result[0]), "source_confirmed_witness": result[1],
                                  "non_matching_precondition_rows": result[2]} for label, result in summary.items()},
            "counts_both_optimizations": modes["O0"]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "receipt", "archive"):
        parser.add_argument(name, type=Path)
    print(json.dumps(audit(parser.parse_args()), indent=2, sort_keys=True))
