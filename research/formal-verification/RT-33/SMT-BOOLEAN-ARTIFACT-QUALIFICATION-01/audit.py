"""Independent proof-position audit and finite Lean fixture extraction."""
import argparse
from copy import deepcopy
from collections import Counter
import json
from pathlib import Path
import re

from check import HERE, FORMAT, digest, key


def terms(wire):
    tokens = iter(re.findall(r"\(|\)|[^\s()]+", wire))
    stack = []
    for token in tokens:
        if token == "(":
            stack.append([])
        elif token == ")":
            closed = stack.pop()
            if stack:
                stack[-1].append(closed)
            else:
                yield closed
        else:
            stack[-1].append(token)
    assert not stack


def formula(wire):
    names, constraints = [], []
    for term in terms(wire):
        if term[0] == "declare-const":
            _, name, sort = term
            assert sort == "Bool"
            names.append(name)
        else:
            operation, constraint = term
            assert operation == "assert"
            constraints.append(constraint)
    return names, constraints


def independent_value(term, values):
    if isinstance(term, str):
        return {"true": True, "false": False, **values}[term]
    kind, *data = term
    operands = [independent_value(t, values) for t in data]
    if kind == "and":
        return all(operands)
    if kind == "or":
        return any(operands)
    if kind == "not":
        return not operands[0]
    if kind == "=":
        return operands[0] == operands[1]
    assert kind == "=>"
    return not operands[0] or operands[1]


def decision(fixture):
    expected = fixture["expected"]
    assert expected["key"] == key(fixture["manifest"], fixture["wire"])
    if not expected["supported"]:
        # Boundary labels were declared independently by the fixed fixture generation.
        return None
    names, assertions = formula(fixture["wire"])
    table = [[independent_value(assertion, {name: bool(index & 1 << col) for col, name in enumerate(names)})
              for assertion in assertions]
             for index in range(2**len(names))]
    supplied = bytes(fixture["payload"])
    suffix = supplied[64:]
    accept = supplied[:64] == expected["key"].encode() and len(suffix) == len(table) and all(
        index < len(truth_values) and not truth_values[index] for index, truth_values in zip(suffix, table)
    )
    assert accept == expected["accepted"]
    return table


def lean_expression(term, symbols):
    if isinstance(term, str):
        return term if term in ("true", "false") else symbols[term]
    op, *children = term
    names = [lean_expression(child, symbols) for child in children]
    if op == "not":
        return f"(!{names[0]})"
    if op == "=>":
        return f"(!{names[0]} || {names[1]})"
    delimiter = {"and": " && ", "or": " || ", "=": " == "}[op]
    return "(" + delimiter.join(names) + ")"


def lean_fixture(fixture):
    names, constraints = formula(fixture["wire"])
    assert len(constraints) == 1
    label = "".join(part.capitalize() for part in fixture["id"].split("_"))
    arity = 2**len(names)
    name = "claim" + label
    expression = lean_expression(constraints[0], {symbol: chr(97 + i) for i, symbol in enumerate(names)})
    lines = [f"def {name} (valuation : Fin {arity}) (_ : Fin 1) : Bool :="]
    for offset in range(len(names)):
        lines.append(f"  let {chr(97 + offset)} := (valuation.val / {2**offset}) % 2 == 1")
    lines.append(f"  {expression}")
    witness = f"witness{label}"
    payload = fixture["payload"][64:]
    entries = ", ".join(map(str, payload))
    lines.append(f"def {witness} (valuation : Fin {arity}) : Nat := #[{entries}][valuation.val]!")
    checked = f"witness{label}Decision"
    if fixture["expected"]["accepted"]:
        lines.extend([f"theorem {checked} : Checked {name} {witness} := by unfold Checked; decide",
                      f"theorem shipped{label}HasNoModel : ¬ ∃ valuation, ∀ lane, {name} valuation lane = true :=",
                      f"  checkedExcludesModel {checked}", f"#print axioms shipped{label}HasNoModel"])
    else:
        lines.append(f"theorem {checked} : ¬ Checked {name} {witness} := by unfold Checked; decide")
    lines.extend([f"#print axioms {checked}", ""])
    return "\n".join(lines)


def audit(data, output=None):
    profiles = json.loads((HERE / "profile-crosswalk.json").read_text())
    assert [row["id"] for row in profiles["theory_profiles"]] == [f"SMT-{n}" for n in range(20, 32)]
    assert len({row["family"] for row in profiles["mandatory_families"]}) == 9
    assert all(row["gate_remaining"] for row in profiles["theory_profiles"])
    assert all(row["next_gate"] for row in profiles["mandatory_families"])
    assert data["protocol_sha256"] == digest(HERE / "protocol.json")
    assert data["cold"]["history"] == {"package_rows": 2, "local_rows": 0,
                                       "certificates_rechecked": 2, "solver_checks_avoided": 2}
    assert data["cold"]["direct_solver_requests"] > 0
    published = {item["run_id"]: item for item in data["rows"].values()}
    assert set(published) == set(data["cold"]["checks"])
    for run, evidence in data["cold"]["checks"].items():
        assert evidence["checked_certificate"]["format"] == FORMAT
        p = published[run]
        fixed = key(p["manifest"], p["wire"])
        assert fixed == bytes(p["payload"][:64]).decode()
        assert evidence["certificate_evidence"]["query_digest"] == fixed
        assert fixed not in data["cold"]["other_actual_queries"]
    source_cases = []
    observations = {}
    for row in data["fixtures"]:
        table = decision(row)
        if row["expected"]["supported"] and row["id"] in {
            "first", "zip", "zip_wrong_order", "zip_missing_pair", "first_continue", "first_drop"
        }:
            source_cases.append(row)
            observations[row["id"]] = {"valuations": len(table), "satisfying": sum(map(all, table))}
    for build in data["artifact_slices"]["builds"].values():
        assert build["observations"] == [fixture["expected"] for fixture in data["fixtures"]]
    expected = {"first": {"valuations": 2, "satisfying": 0}, "zip": {"valuations": 4, "satisfying": 0},
                "first_continue": {"valuations": 2, "satisfying": 1}, "first_drop": {"valuations": 2, "satisfying": 1},
                "zip_wrong_order": {"valuations": 4, "satisfying": 4},
                "zip_missing_pair": {"valuations": 4, "satisfying": 1}}
    assert observations == expected
    if output:
        template = (HERE / "Qualification.lean.in").read_text()
        output.write_text(template.replace("-- EXACT FIXTURES --", "\n".join(map(lean_fixture, source_cases))))
    return {
        "admissions": dict(Counter("accepted" if row["expected"]["accepted"] else
                                   "invalid" if row["expected"]["supported"] else "unsupported"
                                   for row in data["fixtures"])),
        "localized_observations": observations,
    }


def stable(data):
    result = deepcopy(data)
    for check in result["cold"]["checks"].values():
        fp = check["solver"]["fingerprint"]
        assert fp["executable"].startswith("/tmp/boolean-qualification-") and fp["executable"].endswith("/z3")
        del fp["executable"], fp["executable_digest"]
    return result


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    parser.add_argument("--lean-output", type=Path)
    args = parser.parse_args()
    first, second = [json.loads(p.read_text()) for p in (args.first, args.second)]
    assert stable(first) == stable(second)
    assert audit(first) == audit(second)
    result = audit(first, args.lean_output)
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    main()
