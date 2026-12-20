"""Compare exact ordinary named constraints with the typed finite carrier and actual models."""
import argparse
from collections import Counter
import json
from itertools import product
from pathlib import Path
import re
import subprocess

from check import HERE, digest

DOMAIN = tuple(product(range(3), (False, True)))


def oracle(amount, active, variant, scope="joint"):
    leaf = 0 <= amount <= 2 and active == (amount >= 1)
    floor = 0 if variant in ("relax_numeric", "constructor", "wrong_constructor") else 1
    root = amount >= floor and (variant == "omit_boolean" or not active)
    return {"leaf": leaf, "root": root, "joint": leaf and root}[scope]


def authored_predicate(node, state):
    if node["op"] in ("bool", "int"):
        return node["value"]
    if node["op"] == "field":
        assert node["role"] == "self" and node["state"] == "current"
        for segment in node["path"]:
            state = state[segment]
        return state
    assert node["op"] == "binary"
    left, right = [authored_predicate(node[key], state) for key in ("left", "right")]
    return {"and": lambda: left and right, "ge": lambda: left >= right,
            "le": lambda: left <= right, "eq": lambda: type(left) is type(right) and left == right}[node["operator"]]()


def check_authored(row, case):
    declarations = {op["id"]: op for op in row["operations"]
                    if op["op"] in ("put_structure", "put_state_contract")}
    assert declarations["outer"]["fields"] == [{"name": "part", "type": {"struct_impl_hash": {"local": "leaf"}}}]
    assert declarations["outer"]["contract_hash"] == {"local": "root_rule"}
    assert declarations["leaf"]["contract_hash"] == {"local": "leaf_rule"}
    ids = row["identities"]
    scopes = {"leaf": ids["leaf_rule"], "root": ids["root_rule"]}
    matches = {scope: [] for scope in scopes}
    for amount, active in DOMAIN:
        state = {"amount": amount, "active": active}
        inputs = {"leaf": state, "root": {"part": state}}
        for scope, model in inputs.items():
            rules = declarations[f"{scope}_rule"]["rules"]
            assert all(rule["check_boundary"] == "operation_exit" for rule in rules)
            compatible = all(authored_predicate(rule["predicate"], model) for rule in rules)
            assert compatible == oracle(amount, active, case, scope)
            if compatible:
                matches[scope].append(state)
    for result in row["compatibility"]:
        scope, = [name for name, identity in scopes.items() if identity == result["contract_hash"]]
        witness = {item["path"][-1]: json.loads(item["value"].lower()) for item in result["witness"]}
        assert any(all(model[key] == value for key, value in witness.items()) for model in matches[scope])

def query(transaction):
    request = transaction["request"]
    assert request[0] == "(reset)"
    assert request[-2:] == ["(check-sat)", '(echo "llmlang-response-end")']
    assert transaction["forwarded"] == request[:-2] + [f'(set-option :rlimit {transaction["rlimit"]})'] + request[-2:]
    formula = [line for line in request[1:-2] if not line.startswith("(set-option :timeout")]
    declarations = {name: sort for name, sort in (re.fullmatch(r"\(declare-const (field_\d+) (Int|Bool)\)", row).groups()
                    for row in formula if row.startswith("(declare-const"))}
    assert sorted(declarations.values()) in (["Bool", "Int"], ["Int"])
    ground_names = {sort: name for name, sort in declarations.items()}
    predicates = dict((number, body) for body, number in (re.fullmatch(
        r"\(assert \(! (.+) :named rule_(\d+)\)\)", row).groups() for row in formula if ":named rule_" in row))
    if "Bool" not in ground_names:
        ground_names["Bool"] = "unused_active"
        formula.append("(declare-const unused_active Bool)")
    return "\n".join(formula) + "\n", ground_names, predicates


def expected_predicates(amount, active, variant, scope):
    floor = 0 if variant in ("relax_numeric", "constructor", "wrong_constructor") else 1
    sets = {
        "root": [f"(>= {amount} {floor})"] + ([] if variant == "omit_boolean" else [f"(= {active} false)"]),
        "leaf": [f"(= {active} (>= {amount} 1))", f"(and (>= {amount} 0) (<= {amount} 2))"],
    }
    return Counter(sets["leaf"] + sets["root"] if scope == "joint" else sets[scope])


def finite_solver(z3, script, names, variant, scope):
    commands = []
    for amount, active in DOMAIN:
        flag = str(active).lower()
        commands.append(f'(push 1)\n(assert (= {names["Int"]} {amount}))\n'
                        f'(assert (= {names["Bool"]} {flag}))\n(check-sat)\n(pop 1)\n')
    result = subprocess.run([z3, "-in", "-smt2"], input=script + "".join(commands),
                            capture_output=True, text=True, timeout=10, check=True)
    assert not result.stderr, result.stderr
    replies = result.stdout.splitlines()
    assert replies == ["sat" if oracle(amount, active, variant, scope) else "unsat" for amount, active in DOMAIN]
    return [{"amount": amount, "active": active, "status": response}
            for (amount, active), response in zip(DOMAIN, replies, strict=True)]


def check_ordinary(rows, z3):
    ledger = {}
    for case, row in rows.items():
        if case == "wrong_sort":
            assert row["authoring_refusal"] == {"code": "ValidationFailed",
                                               "message": "state predicate operator has incompatible operands"}
            assert not row["backend"]
            continue
        ids = row["identities"]
        assert row["ordinary_commit"]["published"] == (case in ("relax_numeric", "omit_boolean"))
        if not row["ordinary_commit"]["published"]:
            assert row["ordinary_commit"]["formal_status"] == row["status"]
        assert {item["contract_hash"] for item in row["compatibility"]} == {ids["root_rule"], ids["leaf_rule"]}
        assert all(item["status"] == "VERIFIED" for item in row["compatibility"])
        check_authored(row, case)
        combined, = row["joint"]
        assert combined["struct_impl_hash"] == ids["outer"]
        assert len({item["rule_hash"] for item in combined["rules"]}) == len(combined["rules"])
        assert {(tuple(item["component_path"]), item["struct_impl_hash"], item["contract_hash"])
                for item in combined["rules"]} == {((), ids["outer"], ids["root_rule"]),
                                                  (("part",), ids["leaf"], ids["leaf_rule"])}
        calls = [item for item in row["backend"] if "(check-sat)" in item.get("request", [])]
        assert len(calls) == 3
        scopes = []
        verdicts = []
        for item in calls:
            formula, names, predicates = query(item)
            recognized = [scope for scope in ("root", "leaf", "joint") if Counter(predicates.values())
                          == expected_predicates(names["Int"], names["Bool"], case, scope)]
            scope, = recognized
            scopes.append(scope)
            evaluations = finite_solver(z3, formula, names, case, scope)
            expected = ("unknown" if case == "joint_budget" and scope == "joint" else
                        "sat" if any(entry["status"] == "sat" for entry in evaluations) else "unsat")
            assert item["response"] == [expected]
            assert item["rlimit"] == int(expected == "unknown")
            verdicts.append({"scope": scope, "z3": expected, "evaluations": evaluations})
        assert sorted(scopes) == ["joint", "leaf", "root"]

        if case == "conflict":
            assert row["status"] == combined["status"] == "REJECTED"
            assert row["failures"] == ["incompatible-structure-invariants"]
            assert combined["conflicts"] == combined["rules"][:3]
            assert sorted(item["response"] for item in row["backend"]
                          if "(get-unsat-core)" in item.get("request", [])) == [["(rule_0 rule_1 rule_2)"]]
        elif case == "joint_budget":
            assert row["status"] == combined["status"] == "UNKNOWN" and "witness" not in combined
            assert row["failures"] == ["unknown-structure-invariant-compatibility"]
            assert combined["reason"] == "canceled"
            assert [event["response"] for event in row["backend"] if "(get-info :reason-unknown)" in event.get("request", [])
                    ] == [['(:reason-unknown "canceled")']]
        else:
            assert combined["status"] == "VERIFIED"
            witness = combined["witness"]["part"]
            assert oracle(witness["amount"], witness["active"], case)
            if case in ("constructor", "wrong_constructor"):
                assert row["status"] == "UNSUPPORTED" and not row["construction"]
                assert len(row["unsupported"]) == 4 and set(row["failures"]) == {"unsupported-state-contract"}
                assert all(entry["implementation_hash"] == ids["make"] for entry in row["unsupported"])
                expected_flag = "true" if case == "wrong_constructor" else "false"
                asserted = f'amount : 0i64 , active : {expected_flag}'
                assert asserted in row["stored"]["make"]
            else:
                assert row["status"] == "VERIFIED" and row["ordinary_commit"]["published"]
        ledger[case] = sorted(verdicts, key=lambda row: row["scope"])
    return ledger


def stable(value):
    if isinstance(value, dict):
        return {key: stable(item) for key, item in value.items()}
    if isinstance(value, list):
        return [stable(item) for item in value
                if not (isinstance(item, str) and item.startswith("(set-option :timeout "))]
    return value


def main():
    parser = argparse.ArgumentParser()
    for name in ("first", "second", "z3", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    a, b = [json.loads(path.read_text()) for path in (args.first, args.second)]
    assert a["protocol_sha256"] == b["protocol_sha256"] == digest(HERE / "protocol.json")
    assert a["body_sha256"] == b["body_sha256"] == digest(HERE / "bodies.json")
    assert a["z3_sha256"] == b["z3_sha256"] == digest(args.z3)
    assert stable(a) == stable(b)
    audit = check_ordinary(a["variants"], args.z3)
    assert audit == check_ordinary(b["variants"], args.z3)
    args.output.write_text(json.dumps(audit, indent=2, sort_keys=True) + "\n")
    for case, scopes in audit.items():
        print(case, [(row["scope"], row["z3"], sum(entry["status"] == "sat" for entry in row["evaluations"]))
                     for row in scopes])


if __name__ == "__main__":
    main()
