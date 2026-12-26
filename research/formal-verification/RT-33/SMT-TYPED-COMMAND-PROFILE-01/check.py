"""Replay the exact canonical transport of a restricted typed Boolean command profile."""

import argparse
from copy import deepcopy
from hashlib import sha256
from itertools import product
import json
import platform
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
PROFILE = "boolean-commands/v1"
EVIDENCE = "advisory-status-and-checked-model"
HEADER = ["(set-logic QF_UF)", "(set-option :produce-models true)"]
SYMBOL = r"[a-z][a-z0-9]*"
ATOM = rf"(?:{SYMBOL}|\(not {SYMBOL}\))"
TOOLS = {
    "z3": {"sha256": "3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc",
           "arguments": ["-in", "-smt2"]},
    "cvc5": {"sha256": "6aecddf466552b83bb5883756c7955e0c9d5ddcc6d7f45b48c2f6e06a741b102",
             "arguments": ["--lang=smt2", "--incremental"]},
}


class Refused(ValueError):
    """A named unsupported or inapplicable research profile operation."""


def require(condition, label):
    if not condition:
        raise Refused(label)


def literal(token, declared):
    name = token.removeprefix("!")
    require(name in declared, "undeclared-literal")
    return f"(not {name})" if token.startswith("!") else name


def encode(commands):
    declared = []
    depth = 0
    check_current = False
    lines = list(HEADER)
    for command in commands:
        op, *args = command
        if op == "bool":
            require(len(args) == 1 and re.fullmatch(SYMBOL, args[0]) and args[0] not in declared,
                    "invalid-boolean-declaration")
            require(len(declared) < 2 and not depth and len(lines) == len(HEADER) + len(declared),
                    "unsupported-declaration-placement")
            declared.append(args[0])
            lines.append(f"(declare-fun {args[0]} () Bool)")
        elif op == "clause":
            require(1 <= len(args) <= 2, "unsupported-clause-length")
            atoms = [literal(token, declared) for token in args]
            clause = atoms[0] if len(atoms) == 1 else "(or " + " ".join(atoms) + ")"
            lines.append(f"(assert {clause})")
            check_current = False
        elif op == "check":
            require(len(args) <= 2, "unsupported-assumption-count")
            atoms = [literal(token, declared) for token in args]
            lines.append(f"(check-sat-assuming ({' '.join(atoms)}))")
            check_current = True
        elif op == "values":
            require(check_current, "no-current-model-request")
            require(set(args) == set(declared) and len(args) == len(declared),
                    "incomplete-or-duplicate-model-roster")
            lines.append(f"(get-value ({' '.join(args)}))")
        elif op == "push":
            require(not args, "unsupported-frame-arity")
            depth += 1
            lines.append("(push 1)")
            check_current = False
        elif op == "pop":
            require(not args and depth > 0, "frame-underflow-or-arity")
            depth -= 1
            lines.append("(pop 1)")
            check_current = False
        else:
            raise Refused("unsupported-typed-command")
    require(len(declared) == 2 and depth == 0, "incomplete-profile")
    return "\n".join([*lines, "(exit)"]) + "\n"


def read_atoms(text):
    if not text:
        return []
    require(re.fullmatch(rf"{ATOM}(?: {ATOM})*", text), "unsupported-literal-syntax")
    tokens = re.findall(ATOM, text)
    return ["!" + token[5:-1] if token.startswith("(not ") else token for token in tokens]


def decode(wire):
    lines = wire.splitlines()
    require(lines[:2] == HEADER and lines[-1:] == ["(exit)"], "unsupported-wire-header-or-end")
    commands = []
    for line in lines[2:-1]:
        if (match := re.fullmatch(rf"\(declare-fun ({SYMBOL}) \(\) Bool\)", line)):
            commands.append(["bool", match[1]])
        elif (match := re.fullmatch(r"\(assert \(or (.*)\)\)", line)):
            commands.append(["clause", *read_atoms(match[1])])
        elif (match := re.fullmatch(r"\(assert (.*)\)", line)):
            commands.append(["clause", *read_atoms(match[1])])
        elif (match := re.fullmatch(r"\(check-sat-assuming \((.*)\)\)", line)):
            commands.append(["check", *read_atoms(match[1])])
        elif (match := re.fullmatch(rf"\(get-value \(({SYMBOL}(?: {SYMBOL})*)\)\)", line)):
            commands.append(["values", *match[1].split()])
        elif line in {"(push 1)", "(pop 1)"}:
            commands.append([line.split()[0][1:]])
        else:
            raise Refused("unsupported-wire-command")
    require(encode(commands) == wire, "noncanonical-wire")
    return commands


def negotiate(request, wire=None):
    require(request["profile"] == PROFILE, "unsupported-profile")
    require(request["evidence"] == EVIDENCE, "unavailable-evidence-level")
    commands = request["commands"]
    if wire is None:
        wire = encode(commands)
    require(len(wire.encode()) <= request["max_wire_bytes"], "wire-byte-budget")
    require(len(commands) <= request["max_commands"], "typed-command-budget")
    require(decode(wire) == commands, "typed-wire-disagreement")
    return wire


def dispatch(request, backend, wire=None):
    """Send a validated command sequence to a supplied backend."""
    return backend(negotiate(request, wire))


def independent_oracle(subject):
    names = subject["symbols"]
    valuations = [dict(zip(names, values, strict=True)) for values in product((False, True), repeat=2)]
    frames = [list(subject["base_clauses"])]
    result = []
    for operation, *args in subject["trace"]:
        if operation == "push":
            frames.append([])
        elif operation == "pop":
            frames.pop()
        elif operation == "clause":
            frames[-1].append(tuple(args))
        elif operation == "check":
            clauses = [clause for frame in frames for clause in frame] + [(arg,) for arg in args]
            models = []
            for values in valuations:
                true_text = {name if value else "!" + name for name, value in values.items()}
                if all(true_text.intersection(clause) for clause in clauses):
                    models.append(values)
            result.append({"status": "sat" if models else "unsat", "all_models": models})
        elif operation == "values":
            require(len(models) == 1, "oracle-expected-unique-model")
            result.append({"model": models[0]})
    return result


def observed(wire, binary, tool, oracle):
    raw = subprocess.check_output([binary, *tool["arguments"]], input=wire, text=True, timeout=5)
    tokens = re.findall(r"\((?:\s*\([a-z][a-z0-9]* (?:true|false)\)\s*)+\)|sat|unsat", raw)
    require("".join(tokens).replace("\n", "").replace(" ", "") ==
            "".join(raw.split()), "unsupported-solver-response")
    require(len(tokens) == len(oracle), "wrong-solver-answer-count")
    answers = []
    for token, expected in zip(tokens, oracle, strict=True):
        if "status" in expected:
            require(token == expected["status"], "oracle-status-disagreement")
            answers.append({"status": token})
        else:
            values = re.findall(r"\(([a-z][a-z0-9]*) (true|false)\)", token)
            model = {name: value == "true" for name, value in values}
            require(model == expected["model"] and len(model) == len(values), "oracle-model-disagreement")
            answers.append({"model": model})
    return {"wire_observations": raw, "answers": answers}


def fixture(subject):
    commands = [["bool", name] for name in subject["symbols"]]
    commands.extend(["clause", *row] for row in subject["base_clauses"])
    commands.extend(subject["trace"])
    wire = encode(commands)
    return {"profile": PROFILE, "evidence": EVIDENCE, "commands": commands,
            "max_wire_bytes": len(wire.encode()), "max_commands": len(commands)}, wire


def refusals(request, wire):
    controls = [
        ("wrong-profile", request | {"profile": "all-smt"}, wire, "unsupported-profile"),
        ("require-refutation", request | {"evidence": "checked-refutation"}, wire, "unavailable-evidence-level"),
        ("one-byte-below", request | {"max_wire_bytes": len(wire.encode()) - 1}, wire, "wire-byte-budget"),
        ("one-command-below", request | {"max_commands": request["max_commands"] - 1}, wire, "typed-command-budget"),
        ("reset", request, wire.replace("(exit)", "(reset)\n(exit)"), "unsupported-wire-command"),
        ("extra-option", request, wire.replace("(exit)", "(set-option :produce-proofs true)\n(exit)"), "unsupported-wire-command"),
        ("integer-sort", request, wire.replace("() Bool", "() Int", 1), "unsupported-wire-command"),
        ("unknown-assumption", request, wire.replace("(p (not q))", "(z (not q))", 1), "undeclared-literal"),
        ("compound-assumption", request, wire.replace("(p (not q))", "((and p q))", 1), "unsupported-literal-syntax"),
        ("pop-underflow", request, wire.replace("(exit)", "(pop 1)\n(exit)"), "frame-underflow-or-arity"),
        ("stale-model-request", request, wire.replace("(get-value (p q))", "(push 1)\n(pop 1)\n(get-value (p q))", 1),
         "no-current-model-request"),
        ("duplicate-model-symbol", request, wire.replace("(get-value (p q))", "(get-value (p p))", 1),
         "incomplete-or-duplicate-model-roster"),
        ("different-assumption", request, wire.replace("(p (not q))", "((not p) q)", 1), "typed-wire-disagreement"),
        ("extra-formatting", request, wire.replace("(exit)", "\n(exit)"), "unsupported-wire-command"),
    ]
    dispatch_calls = []

    def should_not_start(wire):
        dispatch_calls.append(wire)
        raise AssertionError("refused request reached backend")

    result = []
    for case, modified, incoming, expected in controls:
        if case not in {"one-byte-below", "one-command-below"}:
            modified = modified | {"max_wire_bytes": max(modified["max_wire_bytes"], len(incoming.encode()))}
        try:
            dispatch(deepcopy(modified), should_not_start, incoming)
        except Refused as refused:
            require(str(refused) == expected, f"{case}: {refused}")
            result.append({"case": case, "reason": str(refused), "wire": incoming, "request": modified,
                           "dispatch_calls": len(dispatch_calls)})
        else:
            raise AssertionError(f"unexpected admission: {case}")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("z3", type=Path)
    parser.add_argument("cvc5", type=Path)
    args = parser.parse_args()
    bins = {label: getattr(args, label).resolve(strict=True) for label in TOOLS}
    for label, path in bins.items():
        require(sha256(path.read_bytes()).hexdigest() == TOOLS[label]["sha256"], f"wrong-{label}-artifact")

    cases = {}
    dispatches = 0
    for subject in PLAN["subjects"]:
        request, exact = fixture(subject)
        wire = negotiate(request)
        require(exact == wire == negotiate(request, exact), "canonical-round-trip-disagreement")
        oracle = independent_oracle(subject)
        results = {}
        for label, binary in bins.items():
            dispatches += 1
            results[label] = dispatch(
                request, lambda admitted: observed(admitted, binary, TOOLS[label], oracle), wire
            )
        cases[subject["id"]] = {"request": request, "wire": wire, "all_independent_results": oracle,
                                "observed": results}
    first = cases["assumptions"]
    refusal_rows = refusals(first["request"], first["wire"])
    print(json.dumps({"baseline": PLAN["baseline"], "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
                      "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
                      "python": platform.python_version(), "platform": [platform.system(), platform.machine()],
                      "tools": TOOLS, "subjects": cases, "refusals": refusal_rows, "observed_dispatches": dispatches},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
