"""Check admission, exclusivity and failure guards from the emitted symbolic path artifact."""

import argparse
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from itertools import combinations
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "aa300e09a4fe5f88e38cba36af0f5d17182c1d69"
SYMBOLIC = HERE.parent / "NATIVE-VCG-SYMBOLIC-PATHS-01"
DIRECT = HERE.parent / "NATIVE-VCG-DIRECT-SMT-01/check.py"
STORED = HERE.parent / "NATIVE-VIR-SPG-01/evidence.json"
LOW, HIGH = -(1 << 63), (1 << 63) - 1
DECLARATIONS = {"n": "Int", "cell": "Int"}
INTEGER = r"(\d+|\(- \d+\))"


def exact(path):
    """Load a previous artifact or helper at the exact comparison commit."""
    data = path.read_bytes()
    assert data == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return data


def integer(token):
    """Parse one complete SMT-LIB nonnegative numeral or unary negative term."""
    return -int(token[3:-1]) if token.startswith("(- ") else int(token)


def typed_term(core, expression):
    """Convert the emitted symbolic term into the existing typed integer representation."""
    term = core["Term"]
    match expression:
        case "input" | "entry_cell":
            return term("symbol", "Int", atom="n" if expression == "input" else "cell")
        case ["literal", int(value)]:
            return core["number"](value)
        case ["add", left, right]:
            return term("add", "Int", (typed_term(core, left), typed_term(core, right)))
        case _:
            raise ValueError(expression)


def guard(core, path):
    """Bind each emitted guard to its exact Boolean expectation."""
    parts = []
    for typed, expected in path["guard"]:
        match typed:
            case ["i64", term]:
                atom = core["between"](typed_term(core, term), LOW, HIGH)
            case ["eq" | "lt", left, right]:
                atom = core["predicate"](typed[0], typed_term(core, left), typed_term(core, right))
            case _:
                raise ValueError(typed)
        assert type(expected) is bool
        parts.append(atom if expected else core["predicate"]("not", atom))
    return core["chain"]("and", parts, True)


def question(core, paths, kind):
    """Derive the exact typed search predicate from the complete path roster."""
    guards = [guard(core, path) for path in paths]
    if kind == "overlap":
        pairs = (core["predicate"]("and", first, second) for first, second in combinations(guards, 2))
        return core["chain"]("or", pairs, False)
    if kind == "error":
        errors = [check for check, path in zip(guards, paths, strict=True)
                  if path["exit"] in ("overflow", "assertion_failed")]
        return core["chain"]("or", errors, False)
    admission = core["chain"]("or", guards, False)
    assert kind in ("admitted", "excluded")
    return admission if kind == "admitted" else core["predicate"]("not", admission)


def wire(core, paths, kind, upper, model):
    """Validate and render both input domains and the selected Boolean question."""
    n = typed_term(core, "input")
    cell = typed_term(core, "entry_cell")
    constraints = [core["between"](n, LOW, upper), core["between"](cell, LOW, HIGH), question(core, paths, kind)]
    lines = ["(set-option :produce-models true)", "(set-logic QF_LIA)",
             "(declare-const n Int)", "(declare-const cell Int)"]
    for constraint in constraints:
        assert core["_validate_term"](constraint, DECLARATIONS) == "Bool"
        lines.append(f"(assert {core['render_term'](constraint)})")
    lines.append("(check-sat)")
    if model:
        lines.append("(get-value (n cell))")
    lines.append("(exit)")
    return "\n".join(lines) + "\n"


def solve(core, symbolic, engines, paths, kind, upper, status):
    """Run both solvers and replay each exact SAT projection against the emitted JSON."""
    request = wire(core, paths, kind, upper, status == "sat")
    answers = {}
    for name, executable in engines.items():
        result = subprocess.run(core["command"](executable, name), input=request, text=True,
                                env=environ | {"LC_ALL": "C"}, capture_output=True, check=True, timeout=15)
        stdout = result.stdout.strip()
        assert not result.stderr and stdout.splitlines()[0] == status, (kind, name, stdout, result.stderr)
        answer = {"stdout": stdout}
        if status == "sat":
            model = re.fullmatch(rf"sat\s+\(\(n\s+{INTEGER}\)\s+\(cell\s+{INTEGER}\)\)", stdout)
            assert model, stdout
            n, cell = map(integer, model.groups())
            assert LOW <= n <= upper and LOW <= cell <= HIGH
            observations = symbolic["selected"](paths, n, cell)
            matches = {"admitted": bool(observations), "excluded": not observations,
                       "overlap": len(observations) > 1,
                       "error": any(item[0] in {"overflow", "assertion-failed"} for item in observations)}
            assert matches[kind], (kind, n, cell, observations)
            answer["witness"] = {"n": n, "cell": cell, "observations": observations}
        else:
            assert stdout == "unsat", (kind, stdout)
        answers[name] = answer
    return {"paths": len(paths), "form": kind, "input_domain": [LOW, upper], "cell_domain": [LOW, HIGH],
            "status": status, "wire_sha256": sha256(request.encode()).hexdigest(), "wire": request, "answers": answers}


def main():
    """Replay fixed complete path sets, public domain restrictions and two missing-path controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("z3", "cvc5"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    options = parser.parse_args()
    engines = vars(options)
    inputs = {str(p.relative_to(ROOT)): exact(p)
              for p in (DIRECT, SYMBOLIC / "check.py", SYMBOLIC / "evidence.json", STORED)}
    core = runpy.run_path(str(DIRECT))
    symbolic = runpy.run_path(str(SYMBOLIC / "check.py"))
    artifact = json.loads(inputs[str((SYMBOLIC / "evidence.json").relative_to(ROOT))])
    stored_material = inputs[str(STORED.relative_to(ROOT))]
    assert sha256(stored_material).hexdigest() == artifact["inputs"]["stored"]
    stored = json.loads(stored_material)["subjects"]
    paths = {row["case"]: row["paths"] for row in artifact["emitted"] if "paths" in row}
    no_failure = {"bounded", "excluded", "stored-saturating"}
    cases = {}
    for name, group in paths.items():
        expected = {"admitted": name != "excluded", "excluded": name == "excluded", "overlap": False,
                    "error": name not in no_failure}
        for kind, sat in expected.items():
            cases[f"{name}/{kind}"] = solve(core, symbolic, engines, group, kind, HIGH, "sat" if sat else "unsat")
    for name in ("stored-guarded", "stored-increment"):
        domain = stored[name.removeprefix("stored-")]["binding"]["binding"]["public_domain"]
        assert domain == [LOW, HIGH - 1]
        cases[f"{name}/public-error"] = solve(core, symbolic, engines, paths[name], "error", domain[1], "unsat")
    missing = paths["increment"][:-1]
    cases["removed-overflow/excluded"] = solve(core, symbolic, engines, missing, "excluded", HIGH, "sat")
    assert all(a["witness"]["n"] == HIGH for a in cases["removed-overflow/excluded"]["answers"].values())
    weakened = deepcopy(paths["increment"])
    weakened[1]["guard"].clear()
    cases["unconditional-overflow/overlap"] = solve(core, symbolic, engines, weakened, "overlap", HIGH, "sat")
    print(json.dumps({
        "revision": PIN, "python": platform.python_version(), "tools": {
            name: {"sha256": sha256(tool.read_bytes()).hexdigest(),
                   "version": subprocess.check_output([tool, "--version"], text=True).splitlines()[0]}
            for name, tool in engines.items()},
        "inputs": {name: sha256(blob).hexdigest() for name, blob in inputs.items()},
        "query_bindings": len(cases), "unique_wires": len({row["wire_sha256"] for row in cases.values()}),
        "dispositions_before_engine_duplication": Counter(
            row["status"] for row in cases.values()),
        "replayed_witnesses": sum("witness" in a for row in cases.values() for a in row["answers"].values()),
        "cases": cases,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
