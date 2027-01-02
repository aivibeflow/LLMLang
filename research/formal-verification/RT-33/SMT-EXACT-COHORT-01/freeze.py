"""Freeze proof and model labels for a bounded multi-profile checker corpus."""

from collections import Counter
from fractions import Fraction
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent
PIN = "d2b334e129dc8646e2e41bbe5727c3366ee2e4cd"
FILES = {
    "cnf": "LRAT-CHECKER-BASELINE-01/evidence.json",
    "dimacs": "LLMLANG-LRAT-DIMACS-01/evidence.json",
    "integer": "NATIVE-VCG-DIRECT-SMT-01/evidence.json",
    "lean": "NATIVE-VCG-INDEPENDENT-01/evidence.json",
    "pdg": "VCG-CHECKER-PDG-01/evidence.json",
    "rational": "LINEAR-CERTIFICATE-BINDING-01/evidence.json",
    "bv": "TINY-BV-CHECKED-BOUNDARY-01/evidence.json",
    "array": "SMT-ARRAY-FRAME-01/evidence.json",
    "reader": "NATIVE-VCG-INDEPENDENT-01/check.py",
    "process": "NATIVE-VCG-PROCESS-01/evidence.json",
    "smt_inventory": "SMT-PROOF-INVENTORY-01/evidence.json",
}


def sha(value):
    """Identify immutable bytes from an evidence input or exact query."""
    if isinstance(value, str):
        value = value.encode()
    return sha256(value).hexdigest()


def canonical(value):
    """Encode metadata with stable key order across hash seeds."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def exact(relative):
    """Read the historical input and check the currently published copy."""
    path = RT / relative
    data = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert data == path.read_bytes()
    return data


def cnf_rows(data, decoder):
    """Derive truth-table labels directly from the complete signed clauses."""
    observed = {}
    proof_outcomes = decoder["proof_outcomes"]
    for name, entry in data["positive_inputs"].items():
        header, *rows = entry["cnf"].splitlines()
        _, _, width, count = header.split()
        width, count = int(width), int(count)
        clauses = [tuple(map(int, line.split())) for line in rows]
        assert count == len(clauses) and all(
            row[-1] == 0 and all(0 < abs(lit) <= width for lit in row[:-1]) for row in clauses)
        models = [list(values) for values in product((False, True), repeat=width)
                  if all(any(values[abs(lit) - 1] == (lit > 0) for lit in row[:-1]) for row in clauses)]
        expected = "sat" if models else "unsat"
        if "solver_status" in entry:
            assert entry["solver_status"] == {"sat": "SATISFIABLE", "unsat": "UNSATISFIABLE"}[expected]
        assert models == entry["sat_assignments"] and 2**width == entry["truth_table_size"]
        assert sha(entry["cnf"]) == entry["cnf_sha256"]
        if "certificate" in entry:
            assert sha(entry["certificate"]) == entry["certificate_sha256"]
            assert proof_outcomes[name] == "true" and not models
        observed[name] = {"wire_sha256": entry["cnf_sha256"], "expect": expected, "oracle": "Boolean truth table",
                          "valuations": 2**width, "models": models, "certificate_sha256": entry.get("certificate_sha256")}
    return observed


def checked_affine_rows(assertions):
    """Confirm the archived two-column shape and derive exact integer coefficients."""
    rows = []
    for operator, lhs, rhs in assertions:
        assert operator == "<="
        plus, first, second = lhs
        assert plus == "+"
        columns = []
        for term, variable in ((first, "x"), (second, "y")):
            multiply, coefficient, symbol = term
            assert multiply == "*" and symbol == variable
            columns.append(eval_rational(coefficient, {}))
        bound = eval_rational(rhs, {})
        assert all(value.denominator == 1 for value in (*columns, bound))
        rows.append([*columns, -bound])
    return rows


def eval_int(term, n):
    """Evaluate the already checked scalar query expression using exact integers."""
    op, atom = term["op"], term["atom"]
    if op == "symbol":
        assert atom == "n" and term["sort"] == "Int"
        return n
    if op in {"int", "bool"}:
        return atom
    args = [eval_int(item, n) for item in term["args"]]
    match op:
        case "le":
            return args[0] <= args[1]
        case "lt":
            return args[0] < args[1]
        case "eq":
            return args[0] == args[1]
        case "add":
            return args[0] + args[1]
        case "and":
            return all(args)
        case "or":
            return any(args)
        case "not":
            return not args[0]
        case "ite":
            return args[1] if args[0] else args[2]
        case _:
            raise ValueError(op)


def integers(data, kernel, pdg, parser):
    """Bind exact typed scalar wires to a partition and published kernel evidence."""
    cases = {}
    for name, entry in data["cases"].items():
        query = entry["typed_query"]
        wire = entry["wire_smt2"]
        assert sha(wire) == entry["wire_sha256"]
        parser["validate_binding"](wire, query["formula"], query["lower"], query["upper"])
        cursor = query["lower"]
        signs = []
        for part in entry["integer_sign_partition"]:
            low, high = part["inclusive"]
            assert low == cursor and low <= high
            assert all(eval_int(query["formula"], x) is part["formula"] for x in (low, high, (low + high) // 2))
            signs.append(part["formula"])
            cursor = high + 1
        assert cursor == query["upper"] + 1
        expected = "sat" if any(signs) else "unsat"
        assert expected == query["expected_search_result"]
        assert all(row["search"] == expected for row in entry["searches"].values())
        key = re.sub(r"[-.]", "_", name)
        if expected == "unsat":
            theorem = f"checked_{key}_unsat"
            proof = pdg["cases"][name]["closures"]
            assert proof["kernel"]["digest"] and not proof["external"]["digest"]
            evidence = {"theorem": theorem, "kernel_graph": proof["kernel"]["digest"],
                        "runtime_graph_blocker": proof["external"]["blockers"][0]["reason"]}
            assert theorem in kernel["kernel_axioms"]
        else:
            modeled = {}
            for engine, row in entry["searches"].items():
                n = row["n"]
                assert row["model_replayed"] and query["lower"] <= n <= query["upper"] and eval_int(query["formula"], n)
                assert f"checked_{key}_{engine}" in kernel["kernel_axioms"]
                modeled[engine] = n
            evidence = {"validated_witness_values": modeled}
        cases[name] = {"wire_sha256": entry["wire_sha256"], "expect": expected, "question": query["question"],
                       "subject": query["subject"], "scope": [query["lower"], query["upper"]],
                       "sign_cells": len(signs), **evidence}
    return cases


def eval_rational(term, assignment):
    """Evaluate the fixed affine transport over exact rational values."""
    if isinstance(term, str):
        return assignment[term] if term in assignment else Fraction(term)
    op, *children = term
    args = [eval_rational(child, assignment) for child in children]
    match op:
        case "<=":
            return args[0] <= args[1]
        case "-":
            return -args[0]
        case "+":
            return sum(args)
        case "*":
            return args[0] * args[1]
        case _:
            raise ValueError(op)


def rationals(data, parser):
    """Distinguish explicit rational models from checked affine contradictions."""
    cases = {}
    for name, row in data["optional_direct_comparison"].items():
        wire = row["smt2"]
        assertions = [cmd[1] for cmd in parser["sexps"](wire) if cmd[0] == "assert"]
        witness = row["witness_numerators_and_denominator"]
        if witness:
            x, y, d = witness
            model = {"x": Fraction(x, d), "y": Fraction(y, d)}
            assert all(eval_rational(term, model) for term in assertions)
            expected = "sat"
            evidence = {"exact_numerators_and_denominator": witness}
        else:
            weights = {"direct": (1, 1, 1), "weighted": (1, 2, 1)}[name]
            linear = checked_affine_rows(assertions)
            sums = [sum(w * v for w, v in zip(weights, column, strict=True)) for column in zip(*linear, strict=True)]
            assert sums[0] == sums[1] == 0 and sums[2] > 0
            expected = "unsat"
            evidence = {"nonnegative_weights": weights, "contradiction_intercept": int(sums[2])}
        assert expected == row["oracle"] and set(row["external_verdicts"].values()) == {expected}
        cases[name] = {"wire_sha256": sha(wire), "expect": expected, **evidence}
    return cases


def word(expected, value, low, high):
    """Find the tagged four-bit value before discarding any out-of-range payload."""
    return ["value", value % 16] if low <= value <= high else [expected]


def bitvectors(data):
    """Reconstruct every fixed pair and each of the four finite arithmetic observations."""
    assert data["concrete_pair_order"] == [list(pair) for pair in product(range(16), repeat=2)]
    prefix = data["base_smtlib_prefix"]
    role = data["model_field_order"]
    expected_fields = " ".join(role)
    commands = [prefix.rstrip()]
    rows = []
    zipped = zip(data["concrete_pair_order"], data["independent_math_oracle_rows"],
                 data["solver_results"]["z3"]["rows"], data["solver_results"]["cvc5"]["rows"], strict=True)
    for (a, b), reported, z3, cvc5 in zipped:
        sa, sb = (raw if raw < 8 else raw - 16 for raw in (a, b))
        signed_add = word("overflow", sa + sb, -8, 7)
        unsigned_add = word("overflow", a + b, 0, 15)
        signed_shift, unsigned_shift = (["invalid_count"], ["invalid_count"])
        if b < 4:
            signed_shift = word("overflow", sa * (2**b), -8, 7)
            unsigned_shift = word("overflow", a * (2**b), 0, 15)
        outcomes = [signed_add, unsigned_add, signed_shift, unsigned_shift]
        assert outcomes == reported
        for model in (z3, cvc5):
            assert model[:2] == [a, b] and model[2] == (a + b) % 16 and model[5] == (a << b) % 16
            assert model[3:5] == [outcome[0] == "overflow" for outcome in outcomes[:2]]
            assert model[6] == (b >= 4)
            if b < 4:
                assert model[7:9] == [outcome[0] == "overflow" for outcome in outcomes[2:]]
        block = ["(push 1)", f"(assert (= a #x{a:x}))", f"(assert (= b #x{b:x}))", "(check-sat)",
                 f"(get-value ({expected_fields}))", "(pop 1)"]
        commands.extend(block)
        rows.append({"pair": [a, b], "scoped_commands_sha256": sha("\n".join(block) + "\n"),
                     "expect": "sat", "outcomes": outcomes})
    wire = "\n".join([*commands, "(exit)", ""])
    assert sha(wire) == data["base_smtlib_program_sha256"]
    return {"stream_sha256": sha(wire), "prefix_sha256": sha(prefix), "independent_oracle_rows": rows}


def array_eval(term, values):
    """Evaluate the frozen array fragment with total two-element finite arrays."""
    if isinstance(term, str):
        return values[term]
    op, *args = term
    items = [array_eval(child, values) for child in args]
    match op:
        case "not":
            return not items[0]
        case "=":
            return items[0] == items[1]
        case "select":
            return items[0][items[1]]
        case "store":
            current, index, value = items
            return tuple(value if i == index else old for i, old in enumerate(current))
        case _:
            raise ValueError(op)


def arrays(data, parser):
    """Find finite model witnesses without treating finite absence as an unbounded proof."""
    cases = {}
    for name, row in data["solver_results"].items():
        assert sha(row["wire"]) == row["sha256"]
        assertions = [cmd[1] for cmd in parser["sexps"](row["wire"]) if cmd[0] == "assert"]
        witness = None
        for old0, old1, i, j, v, w in product((0, 1), repeat=6):
            sample = {"m": (old0, old1), "i": i, "j": j, "v": v, "w": w}
            if all(array_eval(term, sample) for term in assertions):
                witness = sample
                break
        expected = "sat" if witness else "unsat"
        assert {engine["stdout"].strip() for engine in row["engines"].values()} == {expected}
        axiom_report, = [line for line in data["axioms"] if line.startswith(f"'ArrayFrame.{name}' ")]
        cases[name] = {"wire_sha256": row["sha256"], "expect": expected, "finite_model": witness,
                       "kernel_axiom_report": axiom_report,
                       "finite_valuation_capacity": 64}
    return cases


def main():
    """Collect the fixed corpus and trust boundaries without performing solver search."""
    blobs = {name: exact(relative) for name, relative in FILES.items()}
    data = {name: json.loads(blob) for name, blob in blobs.items() if name != "reader"}
    parser = runpy.run_path(str(RT / FILES["reader"]))
    cases = {
        "DIMACS": cnf_rows(data["cnf"], data["dimacs"]),
        "QF_LIA": integers(data["integer"], data["lean"], data["pdg"], parser),
        "QF_LRA": rationals(data["rational"], parser),
        "QF_BV": bitvectors(data["bv"]),
        "QF_AX": arrays(data["array"], parser),
    }
    control = {key: row["status"] for key, row in data["process"]["fault_controls"].items()}
    assert len(control) == 7 and control["deadline"] == "wall-timeout"
    stats = {profile: Counter(row["expect"] for row in rows.values()) for profile, rows in cases.items() if profile != "QF_BV"}
    stats["QF_BV"] = {"sat": len(cases["QF_BV"]["independent_oracle_rows"])}
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "counts": stats,
                      "inputs": {FILES[name]: sha(blob) for name, blob in blobs.items()},
                      "cases": cases, "control_checkpoint": {
                          "dimensions": data["dimacs"]["finite_line_counts"],
                          "certificate_outcomes": data["dimacs"]["proof_outcomes"],
                          "rational_controls": data["rational"]["dispositions"],
                          "bv_signedness_differences": data["bv"]["different_signed_unsigned_tags"],
                          "process_faults": control,
                          "foreign_logos_premise": data["pdg"]["foreign_verdict_boundary"],
                      }, "prior_art_source_count": len(data["smt_inventory"]["sources"])}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
