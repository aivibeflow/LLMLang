"""Audit the exact scalar SMT-LIB requests and replay their archived model values."""

from collections import Counter
from copy import deepcopy
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import platform
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "7aeec83f3bf1937d17b17b338007beb71adeeac6"
LOW, HIGH = -(2**63), 2**63 - 1
INPUTS = {
    "queries": "NATIVE-VCG-SYMBOLIC-SMT-01/evidence.json",
    "paths": "NATIVE-VCG-SYMBOLIC-PATHS-01/evidence.json",
    "subjects": "NATIVE-VIR-SPG-01/evidence.json",
    "reader": "NATIVE-VCG-INDEPENDENT-01/check.py",
    "process": "NATIVE-VCG-PROCESS-01/evidence.json",
}


def archive(relative):
    """Read an immutable input and confirm its current published copy."""
    path = HERE.parent / relative
    blob = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert blob == path.read_bytes()
    return blob


def numeral(value):
    """Encode a mathematical integer as a structural SMT-LIB numeral."""
    assert type(value) is int
    return ("-", str(-value)) if value < 0 else str(value)


def term(expression):
    """Translate a scoped typed IR integer expression to a structural term."""
    match expression:
        case "input":
            return "n"
        case "entry_cell":
            return "cell"
        case ["literal", value]:
            return numeral(value)
        case ["add", left, right]:
            return ("+", term(left), term(right))
        case _:
            raise ValueError(expression)


def bounds(expression, lower, upper):
    """Bind an integer expression to ordered inclusive endpoints."""
    return ("and", ("<=", numeral(lower), expression), ("<=", expression, numeral(upper)))


def connective(operator, operands, identity):
    """Build the exact zero-, one- or many-operand wire representation."""
    parts = tuple(operands)
    if not parts:
        return identity
    if len(parts) == 1:
        return parts[0]
    return (operator, *parts)


def guard(path):
    """Derive the signed and polarized predicates for a single path."""
    predicates = []
    for atom, required in path["guard"]:
        match atom:
            case ["i64", expression]:
                predicate = bounds(term(expression), LOW, HIGH)
            case ["eq", left, right]:
                predicate = ("=", term(left), term(right))
            case ["lt", left, right]:
                predicate = ("<", term(left), term(right))
            case _:
                raise ValueError(atom)
        assert type(required) is bool
        predicates.append(predicate if required else ("not", predicate))
    return connective("and", predicates, "true")


def question(paths, kind):
    """Reconstruct a Boolean question from the exact ordered path records."""
    guards = [guard(path) for path in paths]
    match kind:
        case "admitted":
            return connective("or", guards, "false")
        case "excluded":
            return ("not", connective("or", guards, "false"))
        case "overlap":
            return connective("or", (("and", a, b) for a, b in combinations(guards, 2)), "false")
        case "error":
            return connective("or", (g for g, p in zip(guards, paths, strict=True)
                                      if p["exit"] in ("overflow", "assertion_failed")), "false")
        case _:
            raise ValueError(kind)


def schedule(artifact, subjects):
    """Assign every question to a subject, source domain and ordered path list."""
    groups = {row["case"]: row["paths"] for row in artifact["emitted"] if "paths" in row}
    cases = {f"{name}/{kind}": (group, kind, HIGH)
             for name, group in groups.items() for kind in ("admitted", "excluded", "overlap", "error")}
    for name in ("guarded", "increment"):
        lower, upper = subjects[name]["binding"]["binding"]["public_domain"]
        assert lower == LOW and upper == HIGH - 1
        cases[f"stored-{name}/public-error"] = (groups[f"stored-{name}"], "error", upper)
    normal, overflow = groups["increment"]
    assert normal["exit"][0] == "returned" and overflow["exit"] == "overflow"
    cases["removed-overflow/excluded"] = ([normal], "excluded", HIGH)
    weakened = deepcopy(overflow)
    weakened["guard"].clear()
    cases["unconditional-overflow/overlap"] = ([normal, weakened], "overlap", HIGH)
    return cases


def commands(paths, kind, upper, wants_model):
    """Describe the complete request protocol in the restricted adapter profile."""
    prefix = [
        ("set-option", ":produce-models", "true"),
        ("set-logic", "QF_LIA"),
        ("declare-const", "n", "Int"),
        ("declare-const", "cell", "Int"),
        ("assert", bounds("n", LOW, upper)),
        ("assert", bounds("cell", LOW, HIGH)),
        ("assert", question(paths, kind)),
        ("check-sat",),
    ]
    if wants_model:
        prefix.append(("get-value", ("n", "cell")))
    return [*prefix, ("exit",)]


def evaluate(expression, values):
    """Evaluate a recognized wire expression over exact integer and Boolean values."""
    if isinstance(expression, str):
        if expression in values:
            return values[expression]
        if expression in {"true", "false"}:
            return expression == "true"
        return int(expression)
    op, *operands = expression
    args = [evaluate(operand, values) for operand in operands]
    match op:
        case "-":
            return -args[0]
        case "+":
            return args[0] + args[1]
        case "<=":
            return args[0] <= args[1]
        case "<":
            return args[0] < args[1]
        case "=":
            return args[0] == args[1]
        case "not":
            return not args[0]
        case "and":
            return all(args)
        case "or":
            return any(args)
        case _:
            raise ValueError(op)


def model(reader, output):
    """Read the ordered projection from raw successful solver output."""
    status, payload = output.split(maxsplit=1)
    assert status == "sat"
    ((first, second),) = reader(payload)
    assert (first[0], second[0]) == ("n", "cell")
    values = {name: evaluate(value, {}) for name, value in (first, second)}
    assert all(type(values[name]) is int and numeral(values[name]) == raw for name, raw in (first, second))
    return values


def require_wire(reader, wire, wanted):
    """Reject requests with a changed syntax, condition, command or projection."""
    if reader(wire) != wanted:
        raise ValueError("request differs from the bound command sequence")


def controls(reader, cases, rows):
    """Challenge syntax, type, bounds, polarity, identity and command consumption."""
    name = "stored-increment/error"
    wire = rows[name]["wire"]
    wanted = commands(*cases[name], True)
    request = {
        "wrong-sort": wire.replace("(declare-const cell Int)", "(declare-const cell Bool)"),
        "undeclared-cell": wire.replace("(declare-const cell Int)\n", ""),
        "declaration-order": wire.replace("(declare-const n Int)\n(declare-const cell Int)",
                                          "(declare-const cell Int)\n(declare-const n Int)"),
        "wrong-public-domain": wire.replace(f"(<= n {HIGH})", f"(<= n {HIGH - 1})"),
        "wrong-polarity": wire.replace("(assert (not (and ", "(assert (and ", 1).replace(
            f"(<= (+ n 1) {HIGH}))))", f"(<= (+ n 1) {HIGH})))", 1),
        "wrong-subject": rows["stored-guarded/error"]["wire"],
        "wrong-projection": wire.replace("(get-value (n cell))", "(get-value (n n))"),
        "trailing-command": wire + "(check-sat)\n",
        "truncated": wire[:wire.rindex(")")],
        "wrong-logic": wire.replace("QF_LIA", "QF_BV"),
    }
    refused = {}
    for control, changed in request.items():
        assert changed != wire
        try:
            require_wire(reader, changed, wanted)
        except ValueError as error:
            refused[control] = {"sha256": sha256(changed.encode()).hexdigest(), "reason": str(error)}
        else:
            raise AssertionError(control)
    return refused


def process_dispositions(blob):
    """Check that the archived scoped process refusals remain distinct from verdicts."""
    process = json.loads(blob)
    faults = {name: row["status"] for name, row in process["fault_controls"].items()}
    assert faults == {
        "deadline": "wall-timeout", "error": "worker-error", "signal": "worker-signal",
        "exit0_invalid_bytes": "protocol-error", "extra_status": "protocol-error",
        "missing_model": "protocol-error", "wrong_model": "witness-refused",
    }
    for name, row in process["cold"].items():
        recovery = process["recovery"][name]
        assert row["frozen_wire_sha256"] == recovery["frozen_wire_sha256"]
        assert row["status"] == recovery["status"]
    return faults


def main():
    """Check every bound query, replay raw responses and record controls."""
    blobs = {name: archive(path) for name, path in INPUTS.items()}
    reader = runpy.run_path(str(HERE.parent / INPUTS["reader"]))["sexps"]
    original = json.loads(blobs["queries"])
    rows = original["cases"]
    cases = schedule(json.loads(blobs["paths"]), json.loads(blobs["subjects"])["subjects"])
    assert rows.keys() == cases.keys()
    observations = {}
    results = Counter()
    for name, (paths, kind, upper) in cases.items():
        row = rows[name]
        assert row["paths"] == len(paths) and row["form"] == kind
        assert row["input_domain"] == [LOW, upper] and row["cell_domain"] == [LOW, HIGH]
        assert sha256(row["wire"].encode()).hexdigest() == row["wire_sha256"]
        want_model = row["status"] == "sat"
        wanted = commands(paths, kind, upper, want_model)
        require_wire(reader, row["wire"], wanted)
        actual = reader(row["wire"])
        accepted = {}
        assert row["answers"].keys() == {"z3", "cvc5"}
        for engine, reply in row["answers"].items():
            if want_model:
                values = model(reader, reply["stdout"])
                assert all(evaluate(command[1], values) is True for command in actual[4:7])
                assert values == {name: reply["witness"][name] for name in values}
                accepted[engine] = values
            else:
                assert row["status"] == reply["stdout"] == "unsat"
            results[row["status"]] += 1
        observations[name] = {"question": kind, "upper": upper, "wire_sha256": row["wire_sha256"],
                              "sat_projections": accepted}
    assert results == {"sat": 34, "unsat": 46}
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(),
        "inputs": {INPUTS[name]: sha256(blob).hexdigest() for name, blob in blobs.items()},
        "tools_in_original_receipt": original["tools"], "checked_bindings": len(cases),
        "distinct_wires": len({row["wire_sha256"] for row in rows.values()}),
        "recorded_solver_dispositions": results, "observations": observations,
        "refused_controls": controls(reader, cases, rows),
        "archived_process_dispositions": process_dispositions(blobs["process"]),
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
