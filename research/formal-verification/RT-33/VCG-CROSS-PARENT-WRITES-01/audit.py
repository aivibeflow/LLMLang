"""Independently interpret exact ordinary field paths, rules and SMT assertions."""

import argparse
from copy import deepcopy
import hashlib
from itertools import product
import json
import operator
from pathlib import Path
import re
import subprocess


HERE = Path(__file__).resolve().parent
MEMBERS = ("left.amount", "right.amount", "spare.amount")
FIELDS = (*MEMBERS, "stamp")
LOAN = r"let (\w+) = &mut self\.(\w+\.amount);"
STORE = r"\*(\w+) = (-?\d+)i64;"
OPERATORS = {"<=": operator.le, ">=": operator.ge, "=": operator.eq}
MODEL_FAILURE = {
    "reference": None, "reordered": ("order", 1), "redirected": ("order", 2), "negative_parent": ("parent", 2),
}
LEAN_SHA = "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def steps(subject):
    body = subject["update"]["canonicalBody"]
    full = rf"\{{ {LOAN} {LOAN} {STORE} {STORE} \}}"
    match = re.fullmatch(full, body)
    assert match, body
    alias1, path1, alias2, path2, store1, value1, store2, value2 = match.groups()
    aliases = {alias1: path1, alias2: path2}
    assert set(aliases) == {store1, store2} and len(aliases) == 2
    return [(aliases[store1], int(value1)), (aliases[store2], int(value2))]


def parse(line):
    """Parse the restricted balanced SMT S-expressions in this receipt."""
    stack = [[]]
    for token in re.findall(r"\(|\)|[^\s()]+", line):
        if token == "(":
            stack.append([])
        elif token == ")":
            term = stack.pop()
            stack[-1].append(term)
        else:
            stack[-1].append(token)
    assert len(stack) == 1 and len(stack[0]) == 1
    return stack[0][0]


def evaluate(term, args):
    if isinstance(term, str):
        return int(term) if term.isdecimal() else args[term]
    op, *members = term
    values = [evaluate(member, args) for member in members]
    if op == "not":
        value, = values
        return not value
    if op == "-":
        value, = values
        assert type(value) is int
        return -value
    return OPERATORS[op](*values)


def fields_at(entry, updates, step):
    return {**entry, **dict(updates[:step])}


def model_entry(s):
    return all(s[path] >= 0 for path in MEMBERS) and s["left.amount"] <= min(1, s["right.amount"]) and s["stamp"] == 7


def model_goal(name, component, state):
    if name == "stamp":
        return state["stamp"] == 7
    if name == "order":
        return state["left.amount"] <= state["right.amount"]
    if name == "parent":
        return state[f"{component}.amount"] >= 0
    assert name == "exit"
    return state["left.amount"] <= 1


def rule_names(subject, ids):
    names = {}
    expected = {
        (ids["owner_rules"], "write", "eq", ("stamp",)): ("stamp", {"integer": "7"}),
        (ids["owner_rules"], "write", "le", ("left", "amount")): (
            "order", {"field": {"path": ["right", "amount"], "role": "self", "state": "current"}},
        ),
        (ids["parent_rules"], "write", "ge", ("amount",)): ("parent", {"integer": "0"}),
        (ids["owner_rules"], "operation_exit", "le", ("left", "amount")): ("exit", {"integer": "1"}),
    }
    for record in subject["rules"].values():
        relation = record["predicate"]["state"]["binary"]
        left = relation["left"]["field"]
        assert left["state"] == "current" and left["role"] == "self"
        key = (record["contractHash"], record["checkBoundary"], relation["operator"], tuple(left["path"]))
        name, right = expected.pop(key)
        assert relation["right"] == right and record["kind"] == "invariant"
        names[record["ruleHash"]] = name
    assert not expected
    return names


def expected_roles(updates):
    expected = set()
    for i, (path, _) in enumerate(updates, 1):
        component = path.split(".")[0]
        expected.update({("stamp", i, None, (path,)), ("order", i, None, (path,)), ("parent", i, component, (path,))})
    expected.add(("exit", 2, None, tuple(path for path, _ in updates)))
    return expected


def role_key(row, names, ids):
    name = names[row["rule_hash"]]
    component, = row["component_path"] or [None]
    root_type = ids["owner"]
    assert row["implementation_hash"] == ids["update"] and row["root_struct_impl_hash"] == root_type
    assert row["kind"] == "structure_mutation" and row["rule_kind"] == "invariant"
    assert row["struct_impl_hash"] == (ids["parent"] if component else root_type)
    assert row["contract_hash"] == ids["parent_rules" if component else "owner_rules"]
    assert row["check_boundary"] == ("operation_exit" if name == "exit" else "write")
    return name, row.get("step", 2), component, tuple(".".join(path) for path in row["writes"])


def assemble(rows, names, ids, required):
    keys = [role_key(row, names, ids) for row in rows]
    return len(keys) == len(required) and set(keys) == required and all(row["status"] == "VERIFIED" for row in rows)


def audit_case(case, row):
    subject, ids = row["subject"], row["ids"]
    assert subject["owner"]["canonicalDeclaration"]["parents"] == [
        {"name": name, "structImplHash": ids["parent"]} for name in ("left", "right", "spare")
    ]
    assert subject["owner"]["canonicalDeclaration"]["fields"] == [{"name": "stamp", "kind": {"scalar": "I64"}}]
    assert subject["parent"]["canonicalDeclaration"]["fields"] == [{"name": "amount", "kind": {"scalar": "I64"}}]
    for name in ("owner", "parent"):
        assert subject[name]["structImplHash"] == ids[name]
        assert subject[name]["contractHash"] == ids[f"{name}_rules"]
        assert subject[f"{name}_rules"]["stateSignature"]["compatibility"] == "static"

    updates = steps(subject)
    names = rule_names(subject, ids)
    required = expected_roles(updates)
    report = row["state_mutation_checks"]
    keys = [role_key(item, names, ids) for item in report]
    assert len(keys) == len(required) and set(keys) == required
    queries = [wire for wire in row["wires"] if wire.startswith("(declare-const before_0 Int)\n")]
    entry, *goals = [list(map(parse, wire.splitlines())) for wire in queries]
    assert len(goals) == len(keys)
    asserts = []
    declarations = []
    for line in entry:
        if line[0] == "declare-const":
            _, index, sort = line
            assert sort == "Int"
            declarations.append(index)
        else:
            tag, expr = line
            assert tag == "assert"
            asserts.append(expr)
    assert declarations == [f"before_{i}" for i in range(4)]
    unused_parent, = set(MEMBERS) - {path for path, _ in updates}
    mapping = dict(zip(declarations, (updates[0][0], updates[1][0], "stamp", unused_parent), strict=True))
    assert all([op, symbol, bound] in asserts for symbol in declarations for op, bound in (
        (">=", ["-", "9223372036854775808"]), ("<=", "9223372036854775807")
    ))

    counts = [0] * len(keys)
    allowed = 0
    space = [dict(zip(FIELDS, point, strict=True)) for point in product(range(-1, 3), range(-1, 3), range(-1, 3), (6, 7))]
    for state in space:
        arguments = {symbol: state[path] for symbol, path in mapping.items()}
        expected_entry = model_entry(state)
        actual_entry = all(evaluate(expr, arguments) for expr in asserts)
        assert actual_entry == expected_entry, (case, state, mapping)
        allowed += expected_entry
        for i, (key, query) in enumerate(zip(keys, goals, strict=True)):
            assert query[:-1] == entry
            tag, negated = query[-1]
            assert tag == "assert" and negated[0] == "not"
            name, step, component, _ = key
            current = fields_at(state, updates, step)
            expected = not model_goal(name, component, current)
            assert evaluate(negated, arguments) == expected, (case, key, state, query)
            counts[i] += expected_entry and expected

    failed = [key[:2] for key, count in zip(keys, counts, strict=True) if count]
    expected_least = MODEL_FAILURE[case]
    assert failed == ([expected_least] if expected_least else [])
    for key, check, count in zip(keys, report, counts, strict=True):
        assert (check["status"], bool(count)) in {("VERIFIED", False), ("REJECTED", True)}, (key, check, count)
    assert assemble(report, names, ids, required) == (case == "reference")
    if expected_least:
        observation, = row["failures"]
        assert observation["kind"] == "state-contract-on-mutation"
        check = observation["evidence"]
        assert check in report and role_key(check, names, ids)[:2] == expected_least
        name, step, component, _ = role_key(check, names, ids)
        assert fields_at(check["before"], updates[step-1:step], 1) == check["after"]
        assert not model_goal(name, component, check["after"])
        zero = dict(zip(FIELDS, (0, 0, 0, 7), strict=True))
        assert model_entry(zero) and not model_goal(name, component, fields_at(zero, updates, step))

    controls = {}
    if case == "reference":
        first_parent, = [index for index, key in enumerate(keys) if key[:2] == ("parent", 1)]
        omitted = report[:first_parent] + report[first_parent+1:]
        redirected = deepcopy(report)
        redirected[first_parent]["writes"] = [["spare", "amount"]]
        controls = {
            "omit_first_parent": assemble(omitted, names, ids, required),
            "relabel_first_footprint": assemble(redirected, names, ids, required),
            "stamp_query_exactly_duplicated": queries[1] == queries[4],
        }
        assert controls == {"omit_first_parent": False, "relabel_first_footprint": False,
                            "stamp_query_exactly_duplicated": True}
    return {"tested_entries": len(space), "admitted_entries": allowed, "variable_map": mapping,
            "updates": updates, "controls": controls, "distinct_write_exit_queries": len(set(queries[1:])),
            "goals": [{"role": key, "wire_sha256": hashlib.sha256(wire.encode()).hexdigest(), "violations": count}
                      for key, wire, count in zip(keys, queries[1:], counts, strict=True)]}


def kernel(lean):
    source = HERE / "Rules.lean"
    assert sha(lean) == LEAN_SHA
    claims = ("referenceOrder", "referenceFrame", "sameExit", "reorderedFirst", "redirectedSecond", "negativeParent")
    expected = ["'referenceOrder' depends on axioms: [propext]",
                *(f"'{name}' does not depend on any axioms" for name in claims[1:])]
    result = subprocess.run([lean, "-DwarningAsError=true", source], text=True, capture_output=True, check=True, timeout=25)
    assert result.stdout.splitlines() == expected and not result.stderr
    return {"lean_version": subprocess.check_output([lean, "--version"], text=True).strip(),
            "lean_sha256": LEAN_SHA, "module_sha256": sha(source), "axioms": expected}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("capture", "lean"):
        p.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = p.parse_args()
    capture = json.loads(args.capture.read_bytes())
    cases = {key: audit_case(key, value) for key, value in capture["ordinary"].items()}
    print(json.dumps({"capture_sha256": sha(args.capture), "audit_sha256": sha(Path(__file__)), "cases": cases,
                      "kernel": kernel(args.lean)}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
