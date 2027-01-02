"""Replay ordinary repeated projected observations and exact source-derived VCG roles."""

import argparse
from collections import Counter
from hashlib import file_digest
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_bytes())
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from associated_operations_target import EDITION, PLAIN, borrow, function, publish_as, version
from mcp_e2e import apply_request, local, published_verification_runs, scope, server, shutdown_suite_daemons
from mcp_e2e import stop_suite_daemon
from package_certificates_target import traced_z3
from state_exclusive_call_target import projected_record, projected_state_contract, projected_state_rule
from state_mutation_target import binary, field

wires_since = runpy.run_path(str(HERE.parent / "VCG-CROSS-PARENT-WRITES-01/check.py"))["wires_since"]
PACKAGE = "repeated_observation"
PROJECTION = ["left", "base"]
LOWER = [*PROJECTION, "lower"]
UPPER = [*PROJECTION, "upper"]
MIN, MAX = -(1 << 63), (1 << 63) - 1
WRITE = re.compile(r"self\.left\.base\.(lower|upper) = ([12])i64")
CALL = re.compile(r'call\("([a-f0-9]{64})", "([a-f0-9]{64})", &self\.left\.base\)')


def setup(client):
    """Author the shape and exact shared observer before selecting the caller."""
    owner = f"Structure<{PACKAGE}.Owner>"
    leaf = f"Structure<{PACKAGE}.Leaf>"
    owner_rule = projected_state_rule("invariant", "operation_exit", binary(
        "le", field("lower") | {"path": LOWER}, field("upper") | {"path": UPPER}))
    cap = projected_state_rule("invariant", "write", binary("le", field("upper"), {"op": "int", "value": 2}))
    floor = projected_state_rule("invariant", "operation_exit", binary("le", {"op": "int", "value": 0}, field("lower")))
    leaf_rules = projected_state_contract([["lower"], ["upper"]], [cap, floor]) | {"id": "leaf_rules"}
    owner_rules = projected_state_contract([LOWER, UPPER], [owner_rule]) | {"id": "owner_rules"}
    for contract in (leaf_rules, owner_rules):
        contract["state_signature"]["compatibility"] = "static"
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    bodies = PLAN["canonicalProviders"]
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "declare", [
        version("1"), PLAIN, leaf_rules, owner_rules,
        *projected_record("leaf", f"{PACKAGE}.Leaf", [("lower", "I64"), ("upper", "I64")],
                          contract=local("leaf_rules")),
        *projected_record("branch", f"{PACKAGE}.Branch", [("base", {"struct_impl_hash": local("leaf")})]),
        *projected_record("owner", f"{PACKAGE}.Owner", [], [{"name": "left", "struct_impl_hash": local("branch")}],
                          local("owner_rules")),
        function("make", f"() -> {owner}", bodies["make"]["canonicalBody"]), *publish_as("make"),
        function("observe", f"(self: {borrow(leaf, 'shared')}) -> I64", bodies["observe"]["canonicalBody"]),
        *publish_as("observe"),
    ]))


def author(client, label):
    declaration = setup(client)
    ids = declaration["identities"]
    body = PLAN["arms"][label]["canonicalBody"].replace("@observer@", ids["observe"]).replace("@contract@", ids["plain"])
    owner = f"Structure<{PACKAGE}.Owner>"
    work = client.call("apply_change_set", apply_request(declaration["workspace_id"], declaration["revision"], label, [
        PLAIN, function("advance", f"(self: {borrow(owner, 'exclusive')}) -> Unit", body), *publish_as("advance"),
    ]))
    return work, ids | work["identities"], body


def stored_term(node, component):
    """Decode the independently recognized comparison operands from a stored SPG rule."""
    if "integer" in node:
        return int(node["integer"])
    operand = node["field"]
    assert operand["role"] == "self" and operand["state"] == "current"
    path = [*component, *operand["path"]]
    assert path in (LOWER, UPPER), path
    return path[-1]


def read_subject(client, work, ids, body):
    tables = client.call("inspect_spg", {"workspace_id": work["workspace_id"]})["tables"]
    caller = tables["functions"][ids["advance"]]
    provider = tables["functions"][ids["observe"]]
    assert caller["canonicalBody"] == body and provider["canonicalBody"] == "{ self.upper }", (caller, provider)
    signatures = tables["function_signatures"]
    caller_sig = signatures[caller["functionSignatureHash"]]["functionSignatureContent"]
    provider_sig = signatures[provider["functionSignatureHash"]]["functionSignatureContent"]
    assert '"borrow":"exclusive"' in caller_sig and ids["owner"] in caller_sig and caller_sig.endswith("-> Unit")
    assert '"borrow":"shared"' in provider_sig and ids["leaf"] in provider_sig and provider_sig.endswith("-> I64")
    records = {key: tables["structures"][ids[key]] for key in ("owner", "branch", "leaf")}
    assert records["owner"]["contractHash"] == ids["owner_rules"]
    assert records["leaf"]["contractHash"] == ids["leaf_rules"]
    fields = records["leaf"]["canonicalDeclaration"]["fields"]
    assert {row["name"]: row["kind"]["scalar"] for row in fields} == {"lower": "I64", "upper": "I64"}
    assert ids["branch"] in json.dumps(records["owner"]["canonicalDeclaration"]["parents"])
    assert ids["leaf"] in json.dumps(records["branch"]["canonicalDeclaration"]["fields"])
    contracts = {label: tables["contracts"][ids[label]] for label in ("owner_rules", "leaf_rules")}
    expected = {
        "owner_exit_order": ("owner_rules", "operation_exit", "lower", "upper"),
        "leaf_write_upper": ("leaf_rules", "write", "upper", 2),
        "leaf_exit_lower": ("leaf_rules", "operation_exit", 0, "lower"),
    }
    rules = {}
    for rule in tables["contract_rules"].values():
        for component, contract in (([], "owner_rules"), (PROJECTION, "leaf_rules")):
            if rule["contractHash"] != ids[contract]:
                continue
            comparison = rule["predicate"]["state"]["binary"]
            left, right = [stored_term(comparison[side], component) for side in ("left", "right")]
            found = (contract, rule["checkBoundary"], left, right)
            assert comparison["operator"] == "le" and rule["kind"] == "invariant", rule
            role, = [label for label, item in expected.items() if found == item]
            rules[role] = {"name": role, "row": rule, "component": component, "terms": [left, right]}
    assert rules.keys() == expected.keys()
    return {"ids": ids, "caller": caller, "caller_signature": caller_sig, "provider": provider,
            "provider_signature": provider_sig, "records": records, "rules": rules, "contracts": contracts}


def events_for(subject):
    """Recover source occurrence and exact call bindings, preserving repeated pairs."""
    body = subject["caller"]["canonicalBody"]
    assert body.startswith("{ ") and body.endswith("; }")
    ids = subject["ids"]
    events = []
    for step, token in enumerate(body[2:-3].split("; "), 1):
        if match := WRITE.fullmatch(token):
            events.append({"step": step, "kind": "write", "field": match[1], "value": int(match[2])})
        else:
            match = CALL.fullmatch(token)
            assert match and match.groups() == (ids["observe"], ids["plain"]), token
            events.append({"step": step, "kind": "observation", "read": "upper", "callee": match[1],
                           "required": match[2]})
    return events


def value_of(term, state):
    return state[term] if isinstance(term, str) else term


def smt_predicate(rule, state):
    return "(<= {} {})".format(*(value_of(term, state) for term in rule["terms"]))


def holds(rule, state):
    left, right = [value_of(term, state) for term in rule["terms"]]
    return left <= right


def projected_roles(rules, events, start):
    """Interpret each event and derive the independent write, observation and exit roster."""
    rows = []
    state = start.copy()
    for event in events:
        if event["kind"] == "write":
            state[event["field"]] = event["value"]
            rows.append(((event["step"], "write", "leaf_write_upper"), state.copy()))
        else:
            for rule in rules.values():
                rows.append(((event["step"], "observation", rule["name"]), state.copy()))
    for rule in rules.values():
        if rule["row"]["checkBoundary"] == "operation_exit":
            rows.append(((None, "operation_exit", rule["name"]), state.copy()))
    return dict(rows)


def role_for(row, subject):
    name, = [name for name, rule in subject["rules"].items() if rule["row"]["ruleHash"] == row["rule_hash"]]
    return row.get("step"), row["check_boundary"], name


def verify_roles(rows, expected, subject, events):
    """Check occurrence multiplicity, exact binding and footprints against the derived roster."""
    selected = [role_for(row, subject) for row in rows]
    assert len(selected) == len(set(selected)) and set(selected) == set(expected), (selected, list(expected))
    ids = subject["ids"]
    all_writes = [[*PROJECTION, event["field"]] for event in events if event["kind"] == "write"]
    for row in rows:
        step, boundary, name = role_for(row, subject)
        rule = subject["rules"][name]
        assert row["implementation_hash"] == ids["advance"] and row["root_struct_impl_hash"] == ids["owner"]
        assert row["struct_impl_hash"] == ids["leaf" if rule["component"] else "owner"]
        assert row["component_path"] == rule["component"]
        assert row["contract_hash"] == rule["row"]["contractHash"] and row["rule_kind"] == "invariant"
        if boundary == "observation":
            assert row["declared_boundary"] == rule["row"]["checkBoundary"] and row["writes"] == []
            assert row["callee_impl_hash"] == ids["observe"] and row["required_contract_hash"] == ids["plain"]
            assert row["reads"] == [UPPER]
            assert row["component_projection"] == [{"name": "left", "struct_impl_hash": ids["branch"]},
                                                   {"name": "base", "struct_impl_hash": ids["leaf"]}]
        else:
            assert row["reads"] == [] and "callee_impl_hash" not in row
            expected_writes = all_writes if step is None else [[*PROJECTION, events[step - 1]["field"]]]
            assert row["writes"] == expected_writes


def ordinary(client, logs, label):
    work, ids, body = author(client, label)
    subject = read_subject(client, work, ids, body)
    offsets = {path: path.stat().st_size for path in logs.iterdir()}
    verify = client.call("verify_workspace", scope(work))
    report = verify["report"]["report"]
    rows = [row for row in report["state_mutation_checks"] if row["implementation_hash"] == ids["advance"]]
    assert rows, report
    wires = wires_since(logs, offsets)
    intent = PLAN["arms"][label]
    success = intent["commit"] == "published"
    assert verify["report"]["ok"] == success and report["status"] == ("VERIFIED" if success else "REJECTED"), verify
    committed = client.call("commit_workspace", scope(work), succeeds=success)
    stored = []
    if success:
        saved = {}
        for run, obligation in published_verification_runs(committed["package_path"]):
            if obligation["kind"] != "structure_contract_check" or obligation["callerImplHash"] != ids["advance"]:
                continue
            assert run["status"] == "VERIFIED"
            item = saved.setdefault(run["obligationHash"], {"scope": obligation, "receipts": 0})
            assert item["scope"] == obligation
            item["receipts"] += 1
        assert len(saved) == len(rows) and set(item["receipts"] for item in saved.values()) == {2}
        assert len({item["scope"]["verificationContextHash"] for item in saved.values()}) == len(rows)
        assert Counter(item["scope"]["structImplHash"] for item in saved.values()) == Counter(
            row["struct_impl_hash"] for row in rows)
        stored = sorted(saved.items())
    else:
        assert committed["code"] == intent["commit"]
        commit_rows = committed["verification"]["report"]["report"]["state_mutation_checks"]
        assert [row for row in commit_rows if row["implementation_hash"] == ids["advance"]] == rows
    return {"subject": subject, "rows": rows, "wires": wires, "gate": intent["commit"], "obligations": stored,
            "failures": verify["failures"]}


def detached_variants(rows, expected, subject, events):
    """Refuse dropping an entire observed occurrence or collapsing two identical pins."""
    filtered = [row for row in rows if not (row["check_boundary"] == "observation" and row["step"] == 5)]
    assert len(rows) - len(filtered) == 3
    collapsed = [row | {"step": 3} if row["check_boundary"] == "observation" and row["step"] == 5
                 else row for row in rows]
    for invalid in (filtered, collapsed):
        try:
            verify_roles(invalid, expected, subject, events)
        except AssertionError:
            continue
        raise AssertionError("invalid exact role roster accepted")
    return {"omitted_second_role_rows": len(rows) - len(filtered), "omitted_occurrence": "refused",
            "coalesced_role_identity": "refused"}


def audit(capture, label, z3):
    """Match captured solver bytes and model legal entry states independent of Z3 output."""
    subject = capture["subject"]
    events = events_for(subject)
    rules = subject["rules"]
    intent = PLAN["arms"][label]
    assert [event["step"] for event in events if event["kind"] == "observation"] == intent["observationSteps"]
    variables = {"upper": "before_0", "lower": "before_1"}
    projected = projected_roles(rules, events, variables)
    rows = capture["rows"]
    verify_roles(rows, projected, subject, events)
    template = "".join(f"(declare-const {name} Int)\n(assert (>= {name} (- {-MIN})))\n(assert (<= {name} {MAX}))\n"
                       for name in variables.values())
    assumed = [f"(assert {smt_predicate(rule, variables)})\n" for rule in rules.values()]
    raw_wires = capture["wires"]
    prefix = next(wire for wire in raw_wires
                  if wire.startswith(template) and Counter(wire[len(template):].splitlines()) ==
                  Counter("".join(assumed).splitlines()))
    goals = {key: prefix + f"(assert (not {smt_predicate(rules[key[2]], state)}))\n"
             for key, state in projected.items()}
    observed = [wire for wire in raw_wires if wire.startswith(prefix)]
    assert observed[0] == prefix and Counter(observed[1:]) == Counter(goals.values()), observed
    assert observed[1:] == [goals[role_for(row, subject)] for row in rows], observed
    entries = [{"lower": lower, "upper": upper} for lower, upper in product(range(-1, 4), repeat=2)]
    admitted = [entry for entry in entries if all(holds(rule, entry) for rule in rules.values())]
    assert len(admitted) == 6
    counts = Counter()
    for entry in admitted:
        states = projected_roles(rules, events, entry)
        assert states[(None, "operation_exit", "owner_exit_order")] == {"lower": 2, "upper": 2}
        for key, state in states.items():
            counts[key] += not holds(rules[key[2]], state)
    results = []
    for row in rows:
        key = role_for(row, subject)
        replay = subprocess.run([z3, "-in", "-smt2"], input=goals[key] + "(check-sat)\n(exit)\n",
                                capture_output=True, text=True, timeout=10, check=True)
        assert not replay.stderr
        failing = [key[0], key[2]] in intent["failingRoles"]
        assert row["status"] == ("REJECTED" if failing else "VERIFIED")
        assert replay.stdout.strip() == ("sat" if failing else "unsat")
        assert (counts[key] != 0) == failing
        countermodel = None
        if failing:
            state = {name: row["after"]["left.base." + name] for name in variables}
            assert row["before"] == row["after"] and all(type(value) is int and MIN <= value <= MAX for value in state.values())
            assert state == {"lower": 2, "upper": 1} and not holds(rules[key[2]], state)
            countermodel = state
        results.append({"role": key, "solver": replay.stdout.strip(), "rejected_grid_points": counts[key],
                        "goal": goals[key], "ordinary_countermodel": countermodel})
    assert subprocess.check_output([z3, "-in", "-smt2"], input=prefix + "(check-sat)\n(exit)\n",
                                   text=True, timeout=10).strip() == "sat"
    return {"events": events, "finite_admitted_entries": admitted, "finite_grid_points": len(entries),
            "entry": {"wire": prefix, "solver": "sat"}, "roles": results,
            "detached": detached_variants(rows, projected, subject, events) if label == "reference" else None}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "z3"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    for name, expected in PLAN["toolSha256"].items():
        with getattr(args, name).open("rb") as handle:
            assert file_digest(handle, "sha256").hexdigest() == expected, name
    subprocess.run(["git", "diff", "--exit-code", PLAN["serverSource"], PLAN["baseline"], "--",
                    "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"],
                   cwd=ROOT, check=True, capture_output=True)
    trials = {}
    try:
        with TemporaryDirectory(prefix="llmlang-vcg-repeated-observation-") as work:
            for label in PLAN["arms"]:
                run = Path(work) / label
                run.mkdir()
                with patch.dict(os.environ, {"Z3": str(args.z3)}):
                    solver, logs = traced_z3(run)
                state = run / "catalog"
                with patch.dict(os.environ, {"Z3": str(solver), "LC_ALL": "C"}), server(args.server, state) as client:
                    capture = ordinary(client, logs, label)
                stop_suite_daemon(state)
                trials[label] = {"ordinary": capture, "audit": audit(capture, label, args.z3)}
    finally:
        shutdown_suite_daemons()
    reference = trials["reference"]["ordinary"]["subject"]
    for label in ("redirected_store", "omitted_observation_source"):
        control = trials[label]["ordinary"]["subject"]
        assert control["ids"]["advance"] != reference["ids"]["advance"]
        assert {name: value for name, value in control["ids"].items() if name != "advance"} == {
            name: value for name, value in reference["ids"].items() if name != "advance"}
    print(json.dumps({"id": PLAN["id"], "baseline": PLAN["baseline"], "serverSource": PLAN["serverSource"],
                      "python": platform.python_version(), "tools_sha256": PLAN["toolSha256"],
                      "trials": trials}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
