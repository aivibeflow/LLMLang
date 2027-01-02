"""Audit exact ordinary linked proof input and native finite countdown traces."""

import argparse
from gzip import decompress
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy


BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
DECODER = BENCH + "/POB015-DEFINED-DIVISION-01/check.py"
GLOBALS = {"__builtins__": {}}


def capture(archive, name):
    """Bind each analyzed stream to the exact captured bytes."""
    path = archive / name
    body = path.read_bytes() if path.exists() else decompress(path.with_name(name + ".gz").read_bytes())
    assert sha256(body).hexdigest() == path.stem
    return body


def procedure(source, name):
    """Access the named body rather than matching a detached row."""
    header, body = source.split(f"procedure {name}(", 1)[1].split("\n{\n", 1)
    return header, body.split("\n}\n", 1)[0]


def clauses(header, kind):
    """Extract source clauses compiled by the ordinary backend."""
    return [line[len(kind) + 1:-1] for item in header.splitlines()
            if (line := item.strip()).startswith(kind + " ")]


def decode(observation):
    """Recover every state, executed steps and actual completion."""
    material, trailer = divmod(observation, 16)
    steps, complete = divmod(trailer, 2)
    assert 0 <= steps <= 6
    states = []
    for _ in range(steps + 1):
        material, state = divmod(material, 8)
        assert 0 <= state <= 5
        states.append(state)
    assert material == 0
    return {"states": states[::-1], "complete": bool(complete), "steps": steps}


def oracle(n, stutter):
    """Independently give the descending sequence or its bounded stutter tail."""
    if stutter and n > 0:
        return {"states": list(range(n, 0, -1)) + [1] * (7 - n), "complete": False, "steps": 6}
    return {"states": list(range(n, -1, -1)), "complete": True, "steps": n}


def execute(body, n, formula, linked=None):
    """Execute captured branches, range guards and bound modular call sites."""
    def value(text):
        return eval(formula(text), GLOBALS, env)

    env = {"arg_0": n}
    active = [True]
    events = []
    checked = 0
    for source in body.splitlines():
        text = source.strip()
        if not text or re.fullmatch(r"var tmp_\d+: int;", text):
            continue
        if text == "}":
            active.pop()
        elif text == "} else {":
            active[-1] = active[-2] and not active[-1]
        elif match := re.fullmatch(r"if \((.+)\) \{", text):
            active.append(active[-1] and value(match[1]))
        elif not active[-1]:
            continue
        elif match := re.fullmatch(r"if \((.+)\) \{ result_error := (.+); return; \}", text):
            if value(match[1]):
                return (env["result_value"], value(match[2])), events
        elif match := re.fullmatch(r'assert \{:msg "callee public precondition: (\w+)"\} (.+);', text):
            assert match[1] == linked[0] and value(match[2])
            checked += 1
        elif match := re.fullmatch(r"call (tmp_\d+), (tmp_\d+) := required_body_(\w+)\((.+)\);", text):
            assert match[3] == linked[0] and checked == len(events) + 1
            before = value(match[4])
            assert all(eval(formula(clause), GLOBALS, {"arg_0": before}) for clause in linked[1])
            output, inner = execute(linked[2], before, formula)
            assert not inner
            env[match[1]], env[match[2]] = output
            events.append([before, output[0]])
        elif match := re.fullmatch(r"(\w+) := (.+);", text):
            env[match[1]] = value(match[2])
        elif text == "return;":
            assert checked == len(events)
            return (env["result_value"], env["result_error"]), events
        else:
            raise AssertionError(text)
    raise AssertionError("captured body reached no return")


def verify_subjects(entry, source, formula, label):
    """Join stored source/contract/edge pins to the actual submitted procedures."""
    report, subjects = entry["report"], entry["subjects"]
    loop = label == "loop_reference"
    checks = {}
    for name, subject in subjects.items():
        candidates = [check for check in report["checks"]
                      if report["identities"][check["function"]]["implementation_hash"] == subject["implementation"]]
        if loop and name == "trace":
            assert not candidates
            continue
        row, = candidates
        pin = report["identities"][row["function"]]
        assert pin["provided_contract_hash"] == pin["required_or_public_contract_hash"] == subject["contract"]
        header, body = procedure(source, row["body_procedure"])
        checks[name] = (row["function"], header, body)
    step_name, step_header, step_body = checks["step"]
    required = source.split(f"procedure required_body_{step_name}(", 1)[1].split("\nprocedure ", 1)[0]
    step_requires = clauses(step_header, "requires")
    assert step_requires == clauses(required, "requires") and clauses(required, "ensures") == clauses(step_header, "ensures")
    for n in range(-1, 7):
        env = {"arg_0": n}
        pre = all(eval(formula(clause), GLOBALS, env) for clause in step_requires)
        assert pre == (1 <= n <= 5)
        if pre:
            result, calls = execute(step_body, n, formula)
            assert not calls and result == (1 if label.startswith("stutter") and n == 1 else n - 1, 0)
            assert all(eval(formula(clause), GLOBALS, dict(env, result_value=result[0], result_error=0))
                       for clause in clauses(step_header, "ensures"))
    return checks, (step_name, step_requires, step_body)


def audit(args):
    """Independently recalculate every trace, call event and decisive ordinary status."""
    body = args.receipt.read_bytes()
    raw = json.loads(decompress(body) if args.receipt.suffix == ".gz" else body)
    for name in raw["wire"]:
        capture(args.archive, name)
    helper = args.checkout / DECODER
    assert sha256(helper.read_bytes()).hexdigest() == raw["sources"][DECODER]
    formula = runpy.run_path(str(helper))["formula"]
    runs, traces = {}, {}
    for label, entry in raw["claims"].items():
        report, subjects = entry["report"], entry["subjects"]
        expected = {"loop_reference": "UNSUPPORTED", "stutter_strict": "REJECTED"}.get(label, "VERIFIED")
        assert report["status"] == expected and bool(entry["snapshot"]) == (expected == "VERIFIED")
        assert entry["gate"] == ("published" if expected == "VERIFIED" else "VerificationFailed")
        source = capture(args.archive, report["boogie_source_sha256"] + ".bpl").decode()
        checks, linked = verify_subjects(entry, source, formula, label)
        roles = {(item["obligation"]["kind"], item["obligation"]["caller_impl_hash"]): item["status"] for item in entry["runs"]}
        caller = subjects["trace"]["implementation"]
        provider = subjects["step"]["implementation"]
        pins = [item["obligation"].get("caller_required_contract_hash") for item in entry["runs"]
                if item["obligation"]["kind"] == "call_compatibility"]
        assert pins == [subjects["step"]["contract"]]
        assert roles[("body_conformance", provider)] == "VERIFIED"
        assert roles[("body_conformance", caller)] == expected
        assert roles[("public_refinement", caller)] == "VERIFIED"
        calls_status = roles[("call_compatibility", caller)]
        runs[label] = {"body": expected, "publication": entry["gate"], "call_compatibility": calls_status}
        if label == "loop_reference":
            assert calls_status == "UNSUPPORTED" and "trace" not in checks
            blockers = [row for row in report["floating_checks"] if row["status"] == "UNSUPPORTED"]
            assert {row["kind"] for row in blockers} == {"body_conformance", "callee_precondition"}
            assert all(row["implementation_hash"] == caller for row in blockers)
            assert [row["callee_impl_hash"] for row in blockers if row["kind"] == "callee_precondition"] == [provider]
            runs[label]["unsupported_diagnostics"] = sorted(
                (row["kind"], row["diagnostic"]) for row in blockers)
            continue
        assert calls_status == ("UNKNOWN" if label == "stutter_strict" else "VERIFIED")
        assert report["calls"] == [{"caller_impl_hash": caller, "callee_impl_hash": provider,
                                    "required_contract_hash": subjects["step"]["contract"]}]
        _, header, code = checks["trace"]
        assert code.count("callee public precondition:") == code.count(" := required_body_") == 6
        guards = [formula(clause) for clause in clauses(header, "requires")]
        goals = [formula(clause) for clause in clauses(header, "ensures")]
        cases = {}
        for n in range(-1, 7):
            env = {"arg_0": n}
            allowed = all(eval(guard, GLOBALS, env) for guard in guards)
            assert allowed == (0 <= n <= 5)
            if allowed:
                (packed, error), events = execute(code, n, formula, linked)
                assert error == 0
                observed = decode(packed)
                assert observed == oracle(n, label.startswith("stutter"))
                assert events == [list(edge) for edge in zip(observed["states"], observed["states"][1:])]
                verified = all(eval(goal, GLOBALS, dict(env, result_value=packed, result_error=error)) for goal in goals)
                assert verified == (label != "stutter_strict" or n == 0)
                cases[n] = {"trace": observed, "precondition_checked_events": events, "meets_claim": verified}
        if label == "stutter_strict":
            failure, = entry["failures"]
            witness = failure["evidence"]
            assert witness["status"] == "confirmed-source" and witness["kind"] == "body-postcondition"
            start = witness["arguments"]["n"]
            assert decode(witness["observed_outcome"]["value"]) == cases[start]["trace"] and not cases[start]["meets_claim"]
            runs[label]["confirmed_source_witness"] = start
        traces[label] = cases
    strict, truthful = (raw["claims"][label]["subjects"] for label in ("stutter_strict", "stutter_truthful"))
    assert strict["step"] == truthful["step"] and strict["trace"]["body"] == truthful["trace"]["body"]
    assert strict["trace"]["contract"] != truthful["trace"]["contract"]
    native_calls = 0
    for label, modes in raw["native"].items():
        for conditions in modes.values():
            assert conditions["snapshot"] == raw["claims"][label]["snapshot"]
            assert conditions["status"] == "unchecked"
            cases = {n: decode(code) for n, code in conditions["rows"]}
            assert len(cases) == len(conditions["rows"]) == 6
            assert cases == {n: row["trace"] for n, row in traces[label].items()}
            native_calls += len(cases)
    return {"ordinary": runs, "decoded": traces, "native_invocations": native_calls}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "receipt", "archive"):
        parser.add_argument(name, type=Path)
    print(json.dumps(audit(parser.parse_args()), indent=2, sort_keys=True))
