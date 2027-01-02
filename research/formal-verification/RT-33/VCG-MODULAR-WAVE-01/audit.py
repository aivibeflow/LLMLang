"""Independently compare exact native role and formula evidence to source-step rules."""

from collections import Counter
import gzip
from hashlib import sha256
from itertools import product
import json
import operator
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {k: v["canonicalBody"] for k, v in json.loads((HERE / "bodies.json").read_bytes()).items()}
PATH = ["left", "base"]
MAX = (1 << 64) - 1
STATE_FIELDS = ["lower", "upper", "reserve"]
ASSIGN = r"self\.(?:left\.base\.)?(lower|upper) = ([12])i64;"
CMP = {"=": operator.eq, "<=": operator.le, "<": operator.lt, ">": operator.gt, ">=": operator.ge}
LOOP_ROLES = ("index_init_fits", "invariant_entry", "matched_result", "stride_literal_fits",
              "overflow", "preservation", "progress", "exhausted_exit")


def calls(case, method):
    return [entry for entry in case["transcript"] if entry["tool"] == method]


def report(entry):
    return entry["response"]["report"]["report"]


def applied(case):
    result = {}
    for entry in calls(case, "apply_change_set"):
        if not entry["isError"]:
            result.update(entry["response"]["identities"])
    return result


def queries(entry):
    for stream in entry["solverStreams"]:
        for packet in stream.split("(reset)\n")[1:]:
            preamble, check = packet.split("(check-sat)\n", 1)
            assert check.startswith('(echo "llmlang-response-end")\n')
            yield re.sub(r"^\(set-option :[^\n]+\)\n", "", preamble, flags=re.M).strip()


def stored_rules(tables, ids):
    rules = {}
    for rule in tables["contract_rules"].values():
        if rule["contractHash"] not in (ids["leaf_rules"], ids["owner_rules"]):
            continue
        part = "leaf" if rule["contractHash"] == ids["leaf_rules"] else "owner"
        predicate = rule["predicate"]["state"]["binary"]
        terms = []
        for side in ("left", "right"):
            node = predicate[side]
            if "integer" in node:
                terms.append(int(node["integer"]))
            else:
                term = node["field"]
                assert term["role"] == "self"
                terms.append((tuple(term["path"]), term["state"]))
        key = (part, rule["checkBoundary"])
        assert key not in rules
        rules[key] = (rule["ruleHash"], rule["kind"], predicate["operator"], terms)
    expected = {
        ("leaf", "write"): ("invariant", "le", [(("upper",), "current"), 2]),
        ("leaf", "operation_exit"): ("invariant", "le", [(("lower",), "current"), (("upper",), "current")]),
        ("owner", "write"): ("invariant", "le", [(("left", "base", "lower"), "current"), 1]),
        ("owner", "operation_exit"): ("transition", "eq", [(("reserve",), "after"), (("reserve",), "before")]),
    }
    assert {k: v[1:] for k, v in rules.items()} == expected, rules
    return rules


def rule_holds(rule, start, end):
    op, terms = rule[-2:]
    def value(term):
        if isinstance(term, int):
            return term
        path, time = term
        return (start if time == "before" else end)[path[-1]]
    left, right = map(value, terms)
    return left == right if op == "eq" else left <= right


def role_plan():
    # Verification groups rules by component scope and emits each rule's checks in source order.
    yield "provider", "leaf", "write", 1, None, 0, 1
    yield "provider", "leaf", "write", 2, None, 1, 2
    yield "provider", "leaf", "operation_exit", None, None, 0, 2
    for part, rules in (("owner", ("write", "operation_exit")), ("leaf", ("operation_exit", "write"))):
        for boundary in rules:
            if (part, boundary) != ("owner", "operation_exit"):
                yield "caller", part, ("observation", boundary), 1, None, 0, 0
            if boundary == "write":
                for ordinal in range(1, 4):
                    yield "caller", part, boundary, (1 if ordinal < 3 else 2), (ordinal if ordinal < 3 else None), ordinal - 1, ordinal
            else:
                if part == "leaf":
                    yield "caller", part, boundary, 1, None, 0, 2
                yield "caller", part, boundary, None, None, 0, 3


def trace(initial, writes):
    states = [initial]
    for field, value in writes:
        states.append(states[-1] | {field: value})
    return states


def state_expected(ids, rules, provider_writes, caller_write):
    expected = []
    total_writes = [*provider_writes, caller_write]
    for subject, part, event, step, callee_step, before, after in role_plan():
        boundary, declared = event if isinstance(event, tuple) else (event, event)
        rule = rules[(part, declared)]
        writes = provider_writes if subject == "provider" else total_writes
        paths = ([[field] for field, _ in writes] if subject == "provider"
                 else [[*PATH, field] for field, _ in writes])
        row = {"implementation_hash": ids[subject], "struct_impl_hash": ids[part],
               "contract_hash": ids[part + "_rules"], "rule_hash": rule[0], "rule_kind": rule[1],
               "check_boundary": boundary, "step": step, "callee_step": callee_step,
               "writes": paths[before:after], "reads": [], "callee_impl_hash": None,
               "required_contract_hash": None, "component_projection": None,
               "declared_boundary": declared if boundary == "observation" else None,
               "component_path": (PATH if part == "leaf" else []) if subject == "caller" else None,
               "root_struct_impl_hash": ids["owner"] if subject == "caller" else None}
        if subject == "caller" and step == 1:
            row.update(callee_impl_hash=ids["provider"], required_contract_hash=ids["plain"],
                       component_projection=[{"name": name, "struct_impl_hash": ids[p]}
                                             for name, p in (("left", "branch"), ("base", "leaf"))])
        initials = []
        for values in product(range(-1, 4), range(-1, 4), (-1, 0, 1)):
            initial = dict(zip(STATE_FIELDS, values, strict=True))
            if not (initial["lower"] <= initial["upper"] <= 2):
                continue
            if subject == "caller" and initial["lower"] > 1:
                continue
            initials.append(initial)
        violations = []
        for initial in initials:
            states = trace(initial, writes)
            if not rule_holds(rule, states[before], states[after]):
                violations.append((states[before], states[after]))
        row["status"] = "REJECTED" if violations else "VERIFIED"
        expected.append((row, rule, initials, violations, before, after, writes))
    return expected


def match_state_rows(rows, expected):
    assert len(rows) == len(expected), (len(rows), len(expected))
    for source, (want, _, _, violations, _, _, _) in zip(rows, expected, strict=True):
        got = {key: source.get(key) for key in want}
        assert got == want, (got, want)
        if violations:
            keys = ["left.base.lower", "left.base.upper", "reserve"]
            points = [dict(zip(STATE_FIELDS, (source[point][key] for key in keys), strict=True))
                      for point in ("before", "after")]
            assert tuple(points) in violations, (source, violations)


def audit_state(case, label, intent, reference_ids):
    ids = applied(case)
    tables = calls(case, "inspect_spg")[0]["response"]["tables"]
    provider, caller = (tables["functions"][ids[key]] for key in ("provider", "caller"))
    assert provider["canonicalBody"] == BODIES[intent["provider"]]
    assert caller["canonicalBody"] == BODIES[intent["caller"]].replace("@provider@", ids["provider"]).replace(
        "@plain@", ids["plain"])
    assert provider["providedContractHash"] == caller["providedContractHash"] == ids["plain"]
    for key in ("owner", "branch", "leaf"):
        structure = tables["structures"][ids[key]]
        assert structure["structImplHash"] == ids[key]
    rules = stored_rules(tables, ids)
    writes = [(name, int(value)) for name, value in re.findall(ASSIGN, provider["canonicalBody"])]
    (field, value), = re.findall(ASSIGN, caller["canonicalBody"])
    expected = state_expected(ids, rules, writes, (field, int(value)))
    first, *warm = calls(case, "verify_workspace")
    rows = report(first)["state_mutation_checks"]
    match_state_rows(rows, expected)
    cap_fails = [[row.get("step"), row.get("callee_step")] for row in rows if row["status"] == "REJECTED"]
    assert cap_fails == intent["ownerCapFailures"]
    goal_packets = [wire for wire in queries(first) if re.search(r"^\(assert \(not ", wire, re.M)]
    assert len(goal_packets) == len(expected)
    for wire, (row, rule, initials, _, before, after, event_writes) in zip(goal_packets, expected, strict=True):
        scope = row["implementation_hash"] == ids["caller"]
        indices = ("upper", "lower", "reserve") if scope else ("lower", "upper")
        # The declared variable order is checked against the exact labeled entry assumptions.
        manifest = ["(<= before_1 1)", "(<= before_1 before_0)", "(<= before_0 2)"] if scope else [
            "(<= before_0 before_1)", "(<= before_1 2)"]
        assertions = [parse(one)[1] for one in re.findall(r"^\(assert .+\)$", wire, re.M)]
        assert [parse(term) for term in manifest] == assertions[-(len(manifest) + 1):-1]
        assert assertions[-1][0] == "not"
        for initial in initials:
            env = {f"before_{i}": initial[key] for i, key in enumerate(indices)}
            assert all(evaluate(term, env) for term in assertions[:-1])
            states = trace(initial, event_writes)
            assert evaluate(assertions[-1], env) == (not rule_holds(rule, states[before], states[after]))
    commit, = calls(case, "commit_workspace")
    assert commit["isError"] == (not intent["publish"])
    assert report(first)["status"] == ("VERIFIED" if intent["publish"] else "REJECTED")
    assert first["request"] == commit["request"]
    history_counts = []
    if intent["publish"]:
        same, = warm
        assert same["request"] == first["request"] and not list(queries(same))
        assert report(first)["reused_state_checks"] == 0 and report(same)["reused_state_checks"] == 18
        match_state_rows(report(same)["state_mutation_checks"], expected)
        history = [(run, obligation) for run, obligation in commit["publishedRuns"]
                   if obligation["kind"] == "structure_contract_check"]
        assert all(run["status"] == "VERIFIED" and run["obligationHash"] == row["obligationHash"]
                   for run, row in history)
        counts = Counter(row["obligationHash"] for _, row in history)
        assert len(counts) == 15
        assert len({row["verificationContextHash"] for _, row in history}) == 15
        history_counts = sorted(Counter(counts.values()).items())
    else:
        assert not warm and commit["response"]["code"] == "VerificationFailed"
        match_state_rows(commit["response"]["verification"]["report"]["report"]["state_mutation_checks"], expected)
    checks = {}
    target = next(i for i, row in enumerate(rows) if row.get("callee_step") == 2)
    for variant, changed in {
        "missing": rows[:target] + rows[target + 1:],
        "duplicate": rows + [rows[target]],
        "wrong_subject": rows[:target] + [rows[target] | {"implementation_hash": ids["provider"]}] + rows[target + 1:],
        "changed_verdict": rows[:target] + [rows[target] | {
            "status": "VERIFIED" if rows[target]["status"] == "REJECTED" else "REJECTED"}] + rows[target + 1:],
        **({"stale_provider": rows[:target] + [rows[target] | {"callee_impl_hash": reference_ids["provider"]}]
            + rows[target + 1:]} if label == "call_provider" else {}),
    }.items():
        try:
            match_state_rows(changed, expected)
        except AssertionError:
            checks[variant] = "refused"
        else:
            raise AssertionError(variant)
    return {"provider": ids["provider"], "caller": ids["caller"], "roles": len(expected),
            "stateInputs": [len(expected[i][2]) for i in (0, 3)], "rejected": cap_fails,
            "wireGoals": [sha256(wire.encode()).hexdigest() for wire in goal_packets],
            "verifiedHistory": history_counts, "warmSolverChecks": 0 if warm else None,
            "reportedWarmStateReuse": report(warm[0])["reused_state_checks"] if warm else None, "controls": checks}


def parse(text):
    """Parse the narrow emitted SMT term grammar without a solver."""
    stack = [[]]
    for token in re.findall(r"[^\s()]+|[()]", text):
        if token == "(":
            stack.append([])
        elif token == ")":
            stack[-2].append(stack.pop())
        else:
            stack[-1].append(token)
    assert len(stack) == 1
    term, = stack[0]
    return term


def evaluate(term, env):
    if isinstance(term, str):
        if term.isdecimal():
            return int(term)
        if term in ("true", "false"):
            return term == "true"
        return env[term]
    op, *args = term
    if op == "and":
        return all(evaluate(arg, env) for arg in args)
    if op == "or":
        return any(evaluate(arg, env) for arg in args)
    if op == "not":
        return not evaluate(args[0], env)
    if op == "forall":
        bindings, implication = args
        [[var, sort]] = bindings
        connective, guard, claim = implication
        assert sort == "Int" and connective == "=>"
        assert guard[:2] == ["and", ["<=", "0", var]]
        assert guard[2][:2] == ["<", var]
        limit = evaluate(guard[2][2], env)
        assert 0 <= limit <= 8, limit
        return all(evaluate(claim, env | {var: j}) for j in range(limit))
    values = [evaluate(arg, env) for arg in args]
    if op in CMP:
        return CMP[op](*values)
    if op == "+":
        return sum(values)
    if op == "-":
        return -values[0]
    if op == "select":
        array, position = values
        return array(position)
    if op == "store":
        array, position, new = values
        return lambda i: new if i == position else array(i)
    raise AssertionError(term)


def loop_env(cursor, yielded, match):
    return {"len": 0, "cursor": cursor, "calls": cursor, "max_usize": MAX, "indices": lambda i: i,
            "yielded": lambda i: i < cursor or (i == cursor and yielded),
            "outcomes": lambda i: i == cursor and match}


def audit_loop(case, label, intent):
    ids = applied(case)
    tables = calls(case, "inspect_spg")[0]["response"]["tables"]
    subject = tables["functions"][ids["position_iter"]]
    assert subject["canonicalBody"] == BODIES[label]
    stride = int(re.search(r"index = index \+ ([012]);", subject["canonicalBody"])[1])
    assert stride == intent["stride"] and subject["providedContractHash"] == ids["position_contract"]
    rule, = [r for r in tables["contract_rules"].values() if r["contractHash"] == ids["position_contract"]]
    assert rule["predicate"] == {"expression": PLAN["loopProtocol"]["predicate"]}
    verify, = calls(case, "verify_workspace")
    rows = report(verify)["sequence_checks"]
    assert [row["kind"] for row in rows] == ["body_conformance", "public_refinement"]
    assert [row["solver_check"] for row in rows] == [True, False]
    status = "VERIFIED" if intent["publish"] else "UNKNOWN"
    assert all(row["status"] == status and row["implementation_hash"] == ids["position_iter"]
               and row["contract_hash"] == ids["position_contract"] and row["rule_hash"] == rule["ruleHash"]
               for row in rows)
    assert rows[1]["interface_hash"] == ids["position_iter_api"]
    assert report(verify)["status"] == status
    wire, = list(queries(verify))
    _, [disjunction, *goals] = [parse("(assert" + chunk)[1] for chunk in wire.split("(assert")[1:]]
    assert disjunction == "or" and len(goals) == len(LOOP_ROLES)
    counts = dict.fromkeys(LOOP_ROLES, 0)
    for cursor, item, match in product(range(6), (False, True), (False, True)):
        actual = [evaluate(goal, loop_env(cursor, item, match)) for goal in goals]
        misses = item and not match
        expected = [False, False, False, False, False, misses and stride != 1, misses and stride == 0, False]
        assert actual == expected, (label, cursor, item, match, actual)
        for role, failed in zip(LOOP_ROLES, actual, strict=True):
            counts[role] += int(failed)
    overflow = []
    assert goals[4][-1][0] == "not"
    for cursor in (MAX - 2, MAX - 1, MAX):
        actual = evaluate(goals[4][-1], loop_env(cursor, True, False))
        assert actual == (cursor + stride > MAX and cursor != MAX)
        if actual:
            overflow.append(cursor)
    assert bool(overflow) == intent["overflow"]
    assert bool(counts["preservation"]) == intent["preservation"] and bool(counts["progress"]) == intent["progress"]
    commit, = calls(case, "commit_workspace")
    assert verify["request"] == commit["request"] and commit["isError"] == (not intent["publish"])
    if commit["isError"]:
        assert commit["response"]["code"] == "VerificationFailed"
        assert all(row["reason"] == "a verification condition has a countermodel" for row in rows)
        assert list(queries(commit)) == [wire]
    return {"roles": [row["kind"] for row in rows], "status": status, "sampleHeads": 24,
            "wireSha256": sha256(wire.encode()).hexdigest(), "violations": counts,
            "directedOverflowViolations": overflow}


def audit_scalar(case, label, intent):
    author, = calls(case, "apply_change_set")
    before, after = [entry["response"] for entry in calls(case, "inspect_workspace")]
    assert all(not list(queries(entry)) for entry in case["transcript"])
    subject, = [op for op in author["request"]["operations"] if op.get("id") == "count" and op["op"] == "put_function"]
    assert subject["canonical_body"] == BODIES[label]
    if label == "scalar_acyclic":
        assert not author["isError"] and after["revision"] == before["revision"] + 1
        ids = applied(case)
        tables = calls(case, "inspect_spg")[0]["response"]["tables"]
        edge, = tables["verification_obligations"].values()
        assert (edge["kind"], edge["callerImplHash"], edge["calleeImplHash"], edge["callerRequiredContractHash"]) == (
            "call_compatibility", ids["count"], ids["leaf"], ids["zero"])
        return {"author": "accepted", "ordinaryEdge": "call_compatibility", "solverQueries": 0}
    result = author["response"]
    assert author["isError"] and result["code"] == intent["author"] and "cyclic local identities: count" in result["message"]
    assert before == after
    return {"author": result["code"], "message": result["message"], "workspaceChanged": False,
            "solverQueries": 0, "rankModel": intent["rank"]}


def main(path):
    raw = Path(path).read_bytes()
    data = json.loads(gzip.decompress(raw) if raw.startswith(b"\x1f\x8b") else raw)
    assert data["baseline"] == PLAN["baseline"]
    for key in ("protocol", "bodies"):
        assert sha256((HERE / (key + ".json")).read_bytes()).hexdigest() == data[key + "Sha256"]
    assert data["arms"].keys() == PLAN["arms"].keys()
    reference_ids = applied(data["arms"]["call_reference"])
    output = {}
    for label, intent in PLAN["arms"].items():
        case = data["arms"][label]
        assert "captureError" not in case, case.get("captureError")
        if label.startswith("call_"):
            result = audit_state(case, label, intent, reference_ids)
        elif label.startswith("position_"):
            result = audit_loop(case, label, intent)
        else:
            result = audit_scalar(case, label, intent)
        output[label] = result
    assert output["call_provider"]["provider"] != output["call_reference"]["provider"]
    assert output["call_redirect"]["provider"] == output["call_reference"]["provider"]
    assert len({output[label]["caller"] for label in output if label.startswith("call_")}) == 3
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main(sys.argv[1])
