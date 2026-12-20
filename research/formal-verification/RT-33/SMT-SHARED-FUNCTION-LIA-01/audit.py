"""Independently type-check exact wires and compare direct decisions to a finite oracle."""

import argparse
from copy import deepcopy
import hashlib
from itertools import product
import json
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
LEAN_SHA = "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"
NOMINAL = "Carrier"
NUMBERS = range(3)
KEYS = ("x", "y", "p", "q")
EXPECTED = {
    "lia_only": "sat", "uf_only": "sat", "mixed_conflict": "unsat",
    "without_reverse_order": "sat", "without_right_bridge": "sat", "without_strict_increase": "sat",
    "same_reply_distinct_points": "sat",
}


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def parse(text):
    rows = [[]]
    for part in re.findall(r"[()]|[^\s()]+", text):
        if part == "(":
            rows.append([])
        elif part == ")":
            assert len(rows) > 1
            node = rows.pop()
            rows[-1].append(node)
        else:
            rows[-1].append(part)
    assert len(rows) == 1
    return rows[0]


def sort(term, declarations, signature):
    if isinstance(term, str):
        return "Int" if term.isdecimal() else declarations[term]
    head, *args = term
    types = tuple(sort(arg, declarations, signature) for arg in args)
    if head == "read":
        assert signature and types == (signature[0],)
        return signature[1]
    if head in ("<=", "<", "+"):
        assert types == ("Int", "Int"), (term, types)
        return "Int" if head == "+" else "Bool"
    if head in ("=", "distinct"):
        assert len(types) == 2 and types[0] == types[1], (term, types)
        return "Bool"
    assert head == "and" and types == ("Bool", "Bool")
    return "Bool"


def read_wire(wire):
    statements = parse(wire)
    header, logic = statements.pop(0)
    assert header == "set-logic" and logic in {"QF_LIA", "QF_UF", "QF_UFLIA"}
    constants = {}
    assertions = []
    signature = None
    allowed = {"Int", "Bool"}
    for head, *items in statements:
        if head == "declare-sort":
            label, cardinality = items
            assert cardinality == "0" and label not in allowed
            allowed.add(label)
        elif head == "declare-const":
            name, kind = items
            assert name not in constants and kind in allowed
            constants[name] = kind
        elif head == "declare-fun":
            name, (input_kind,), output_kind = items
            assert name == "read" and signature is None and {input_kind, output_kind} <= allowed
            signature = input_kind, output_kind
        else:
            term, = items
            assert head == "assert" and sort(term, constants, signature) == "Bool"
            assertions.append(term)
    assert tuple(constants) == KEYS
    target = NOMINAL if logic == "QF_UF" else "Int"
    assert set(constants.values()) == {target}
    assert signature == (None if logic == "QF_LIA" else (target, target))
    return logic, constants, signature, assertions


def evaluate(term, assignment, lookup):
    if isinstance(term, str):
        return int(term) if term.isdecimal() else assignment[term]
    head, first, *rest = term
    lhs = evaluate(first, assignment, lookup)
    if head == "read":
        assert not rest
        return lookup[lhs]
    second, = rest
    rhs = evaluate(second, assignment, lookup)
    if head == "+":
        return lhs + rhs
    if head == "<=":
        return lhs <= rhs
    if head == "<":
        return lhs < rhs
    if head == "=":
        return lhs == rhs
    if head == "distinct":
        return lhs != rhs
    assert head == "and"
    return lhs and rhs


def predicate(label, x, y, p, q, read):
    if label == "uf_only":
        return p != q and (x != y or p == q)
    if label == "lia_only":
        return x == y and p < q
    if label == "without_reverse_order":
        return x <= y and p < q and read[x] == p and read[y] == q
    if label == "without_right_bridge":
        return x == y and p < q and read[x] == p
    if label == "without_strict_increase":
        return x == y and p <= q and read[x] == p and read[y] == q
    if label == "same_reply_distinct_points":
        return x < y and p == q and read[x] == p and read[y] == q
    assert label == "mixed_conflict"
    return x == y and p < q and read[x] == p and read[y] == q


def finite(label, assertions):
    matches, population = 0, 0
    carrier = range(4) if label == "uf_only" else NUMBERS
    tables = tuple(product(NUMBERS, repeat=3)) if label not in ("uf_only", "lia_only") else (None,)
    for point in product(carrier, repeat=4):
        x, y, p, q = point
        if label == "uf_only":
            # A table extension exists precisely when a shared key requires one value.
            # Overwriting a conflicting duplicate key makes at least one assertion false.
            tables = ({x: p, y: q},)
        assignment = dict(zip(KEYS, point, strict=True))
        for read in tables:
            predicted = predicate(label, x, y, p, q, read)
            observed = all(evaluate(expr, assignment, read) for expr in assertions)
            assert predicted == observed, (label, point, read)
            matches += predicted
            population += 1
    return population, matches


def normalize(node, kind):
    if kind == "Int":
        if isinstance(node, str) and node.isdecimal():
            return int(node)
        if isinstance(node, list) and len(node) == 2 and node[0] == "-" and node[1].isdecimal():
            return -int(node[1])
        raise AssertionError(("not an integer", node))
    assert kind == NOMINAL
    if isinstance(node, str):
        assert re.fullmatch(r"Carrier!val!\d+", node)
        return node
    tag, atom, name = node
    assert tag == "as" and name == NOMINAL and re.fullmatch(r"@Carrier_\d+", atom)
    return atom


def key(term):
    if isinstance(term, str):
        return term
    return "(" + " ".join(key(item) for item in term) + ")"


def observed_values(raw, projection, constants, signature):
    status, values = parse(raw)
    assert status == "sat" and [key(term) for term, _ in values] == projection
    return {
        key(term): normalize(value, sort(term, constants, signature))
        for term, value in values
    }


def validate(projection, values, logic, assertions):
    if list(values) != projection:
        return False
    assignment = {name: values[name] for name in KEYS}
    lookup = {}
    if logic == "QF_UFLIA":
        lookup = {i: values[f"(read {i})"] for i in NUMBERS}
        if not all(type(value) is int for value in values.values()):
            return False
        for label in ("x", "y"):
            index = assignment[label]
            if index not in lookup or values[f"(read {label})"] != lookup[index]:
                return False
    elif logic == "QF_UF":
        for label in ("x", "y"):
            point, output = assignment[label], values[f"(read {label})"]
            if point in lookup and lookup[point] != output:
                return False
            lookup[point] = output
    return all(evaluate(expr, assignment, lookup) for expr in assertions)


def verify_capture(item):
    assert item["sha256"] == sha(item["submitted"].encode())


def clean_status(item):
    verify_capture(item)
    token = item["stdout"].strip()
    if item["exit"] == 0 and not item["stderr"] and token in {"sat", "unsat", "unknown"}:
        return token
    return "process_or_response_error"


def required_disposition(status, profile_supports, valid_countermodel=False):
    """Only classify a required research check. The fixture has no proof route."""
    if not profile_supports:
        return "unsupported"
    if status == "sat" and valid_countermodel:
        return "counterexample"
    if status == "unsat":
        return "unresolved_missing_independent_proof"
    return "unresolved"


def exact_changes(cases):
    base = cases["mixed_conflict"]["wire"]
    without_reverse = base.replace("(assert (<= y x))\n", "")
    without_bridge = base.replace("(assert (= q (read y)))\n", "")
    weak_order = base.replace("(assert (<= (+ p 1) q))", "(assert (<= p q))")
    assert base != without_reverse != without_bridge != weak_order
    for name, expected in (("without_reverse_order", without_reverse), ("without_right_bridge", without_bridge),
                           ("without_strict_increase", weak_order)):
        assert cases[name]["wire"] == expected


def audited_cases(capture):
    exact_changes(capture["comparative"])
    ledger = {}
    for label, row in capture["comparative"].items():
        logic, constants, signature, assertions = read_wire(row["wire"])
        scope, projection = row["scope"], row["scope"][-1]
        assert scope[1:6] == [label, "satisfiability_of_assertions", capture["baseline"], logic, sha(row["wire"].encode())]
        assert row["scope_sha256"] == sha(json.dumps(scope, separators=(",", ":")).encode())
        tested, matches = finite(label, assertions)
        expected = EXPECTED[label]
        assert bool(matches) == (expected == "sat")
        solver_status = {}
        for name, pair in row["solvers"].items():
            decision = pair["decision"]
            command = "(set-option :produce-models true)\n" + row["wire"] + "(check-sat)\n"
            assert decision["submitted"] == command
            status = clean_status(decision)
            assert status == expected
            values = None
            if status == "sat":
                replay = pair["model"]
                model_request = command + f"(get-value ({' '.join(projection)}))\n(exit)\n"
                assert replay["submitted"] == model_request and replay["exit"] == 0 and not replay["stderr"]
                verify_capture(replay)
                values = observed_values(replay["stdout"], projection, constants, signature)
                assert validate(projection, values, logic, assertions)
            else:
                assert "model" not in pair
            solver_status[name] = {"status": status, "verified_projection": values,
                                   "disposition": "checked_comparison_witness" if values else "unverified_solver_verdict",
                                   "required_research_disposition": required_disposition(status, True, bool(values))}
        ledger[label] = {"tested_candidates": tested, "satisfying_candidates": matches, "solvers": solver_status}
    return ledger


def negative_controls(capture, results):
    selected = capture["comparative"]["mixed_conflict"]
    wire = selected["wire"]
    logic, _, _, assertions = read_wire(wire)
    projection = selected["scope"][-1]
    loose = results["without_right_bridge"]["solvers"]["z3"]["verified_projection"]
    loose_wire = capture["comparative"]["without_right_bridge"]["wire"]
    _, _, _, relaxed = read_wire(loose_wire)
    partial = {key: value for key, value in loose.items() if key != "(read y)"}
    renamed = {key.replace("(read y)", "(other y)"): value for key, value in loose.items()}
    changed = deepcopy(loose)
    changed["(read y)"] = changed["q"]
    shifted = deepcopy(capture["comparative"]["without_right_bridge"]["scope"])
    shifted[-2] = selected["scope"][-2]
    checks = {
        "loose_model_after_reinstate": validate(projection, loose, logic, assertions),
        "partial_projection": validate(projection, partial, logic, relaxed),
        "renamed_lookup": validate(projection, renamed, logic, relaxed),
        "inconsistent_shared_application": validate(projection, changed, logic, relaxed),
        "relabeled_scope_with_old_identity": sha(json.dumps(shifted, separators=(",", ":")).encode()) ==
                                             capture["comparative"]["without_right_bridge"]["scope_sha256"],
    }
    assert not any(checks.values())

    command = "(set-option :produce-models true)\n" + wire + "(check-sat)\n"
    for name, controls in capture["controls"].items():
        cap = controls["resource_limit"]
        reason = controls["resource_reason"]
        prefix = "(set-option :rlimit 1)\n" if name == "z3" else ""
        assert cap["submitted"] == prefix + command
        assert ("--rlimit=1" in cap["command_options"]) == (name == "cvc5")
        assert clean_status(cap) == "unknown"
        verify_capture(reason)
        reason_word = '"canceled"' if name == "z3" else "resourceout"
        assert reason["submitted"] == cap["submitted"] + "(get-info :reason-unknown)\n(exit)\n"
        assert reason["stdout"] == f"unknown\n(:reason-unknown {reason_word})\n" and not reason["stderr"]
        checks[f"{name}_resource_bound"] = {"process": "unknown", "reason": reason_word.strip('"'),
                                           "required_research_disposition": required_disposition("unknown", True)}
        for label, decl in (
            ("wrong_bool_sort", "(declare-const q Bool)"),
            ("wrong_nominal_sort", "(declare-sort Wrong 0)\n(declare-const q Wrong)"),
        ):
            control = controls[label]
            altered = wire.replace("(declare-const q Int)", decl)
            assert control["submitted"] == "(set-option :produce-models true)\n" + altered + "(check-sat)\n"
            try:
                read_wire(altered)
            except AssertionError:
                pass
            else:
                raise AssertionError("independent typed reader accepted changed sort")
            checks[f"{name}_{label}"] = {"process": clean_status(control), "independent": "type_refusal"}
    return checks


def kernel(lean):
    source = HERE / "Relation.lean"
    expected = [
        "'sharedConflict' depends on axioms: [propext, Quot.sound]",
        *(f"'{name}' does not depend on any axioms" for name in ("removeReverse", "removeBridge", "noninjective")),
    ]
    assert sha(lean.read_bytes()) == LEAN_SHA
    proc = subprocess.run([lean, "-DwarningAsError=true", source], capture_output=True, text=True, check=True, timeout=25)
    assert proc.stdout.splitlines() == expected and not proc.stderr
    return {"tool_sha256": LEAN_SHA, "version": subprocess.check_output([lean, "--version"], text=True).strip(),
            "module_sha256": sha(source.read_bytes()), "axioms": expected}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("raw", "lean"):
        cli.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    args = cli.parse_args()
    payload = args.raw.read_bytes()
    capture = json.loads(payload)
    assert capture["capability"]["status"] == "unsupported_by_frozen_research_profile"
    assert required_disposition("unsat", False) == "unsupported"
    assert required_disposition("sat", True) == "unresolved"
    cases = audited_cases(capture)
    controls = negative_controls(capture, cases)
    summary = {"raw_sha256": sha(payload), "audit_sha256": sha(Path(__file__).read_bytes()), "cases": cases,
               "controls": controls, "lean": kernel(args.lean),
               "required_frozen_profile_disposition": required_disposition("unsat", False),
               "production_route": "unexercised"}
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
