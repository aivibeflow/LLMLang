"""Check a bounded DIMACS text profile and replay the exact LRAT certificate pairs."""

import argparse
from collections import Counter
from hashlib import sha256
from itertools import permutations, product
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "9deb9f2dd51fc9dda63c299161dbda56015cb6ba"
RT = HERE.parent
TRACE = RT / "LLMLANG-LRAT-TRACE-01"
BASELINE = RT / "LRAT-CHECKER-BASELINE-01"
NATIVE = RT / "LLMLANG-LRAT-ORDERED-01"
MODULES = {"Ordered": NATIVE / "Ordered.lean", "Strict": BASELINE / "Strict.lean",
           "Trace": TRACE / "Trace.lean", "Wire": TRACE / "Wire.lean",
           "Dimacs": HERE / "Dimacs.lean"}


def exact(path):
    """Use the immutable prior sources, formula bodies and check results."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert data == path.read_bytes()
    return data


def oracle(text):
    """Read the stated ASCII grammar independently using whole-line matching."""
    if len(text.encode()) > 1024 or not text.endswith("\n"):
        return None
    header, *rows = text[:-1].split("\n")
    matched = re.fullmatch(r"p cnf ([1-3]) (0|[1-9][0-9]?)", header)
    if not matched:
        return None
    bound, count = map(int, matched.groups())
    if count > 32 or count != len(rows):
        return None
    clauses = []
    for row in rows:
        if not re.fullmatch(r"(?:-?[123] )*0", row):
            return None
        values = tuple(map(int, row.split(" ")[:-1]))
        magnitudes = tuple(map(abs, values))
        if magnitudes != tuple(sorted(set(magnitudes))) or any(magnitude > bound for magnitude in magnitudes):
            return None
        clauses.append(values)
    return bound, clauses


def input_cases(baseline):
    """Enumerate the small distinct-variable clause universe and manual format controls."""
    signs = (1, -1)
    rows = [tuple(a * b for a, b in zip(variables, polarities, strict=True))
            for width in range(4) for variables in permutations((1, 2, 3), width)
            for polarities in product(signs, repeat=width)]
    assert len(rows) == 79
    cases = {}
    for bound in (1, 2, 3):
        for index, row in enumerate(rows):
            literals = "".join(f"{value} " for value in row)
            cases[f"clause-{bound}-{index}"] = f"p cnf {bound} 1\n{literals}0\n"
    cases |= {f"archive-{name}": row["cnf"] for name, row in baseline["positive_inputs"].items()}
    cases |= {
        "no-clauses": "p cnf 3 0\n",
        "maximum-clauses": "p cnf 1 32\n" + "1 0\n" * 32,
        "missing-final-lf": "p cnf 2 1\n1 0",
        "crlf": "p cnf 2 1\r\n1 0\r\n",
        "declared-count-too-small": "p cnf 1 0\n1 0\n",
        "declared-count-too-large": "p cnf 1 2\n1 0\n",
        "row-permutation": "p cnf 2 1\n2 1 0\n",
        "wrong-width": "p cnf 4 1\n1 0\n",
        "zero-width": "p cnf 0 1\n0\n",
        "zero-inside-row": "p cnf 1 1\n1 0 -1 0\n",
        "row-without-terminator": "p cnf 1 1\n1\n",
        "duplicated-literal": "p cnf 1 1\n1 1 0\n",
        "opposite-literals": "p cnf 1 1\n1 -1 0\n",
        "empty-line": "p cnf 1 1\n1 0\n\n",
        "space-before-lf": "p cnf 1 1\n1 0 \n",
        "double-separator": "p cnf 1 1\n1  0\n",
        "leading-zero": "p cnf 1 01\n1 0\n",
        "noncanonical-literal": "p cnf 1 1\n+1 0\n",
        "leading-comment": "c note\np cnf 1 1\n1 0\n",
        "trailing-comment": "p cnf 1 1\n1 0\nc note\n",
        "non-ascii": "p cnf 1 1\n１ 0\n",
        "oversize": "p cnf 1 1\n1 0\n" + " " * 1024,
        "too-many-clauses": "p cnf 1 33\n" + "1 0\n" * 33,
    }
    return cases


def proof_cases(baseline, helper, trace):
    """Reuse each real certificate and archived malformed or wrong-formula control."""
    positives = {name: row["certificate"] for name, row in baseline["positive_inputs"].items() if "certificate" in row}
    _, controls = helper["proof_source"](positives)
    reordered = positives["four"].replace("7 0 6 5 2 0\n", "7 0 2 6 5 0\n")
    cases = ({name: (name, proof, "checked") for name, proof in positives.items()} | controls |
             {"order_only": ("four", reordered, "checker-refused")})
    assert {name: str(result == "checked").lower() for name, (_, _, result) in cases.items()} == trace["text_outcomes"]
    return cases


def lean_string(text):
    """Embed exact fixture text as a Lean string literal."""
    return json.dumps(text, ensure_ascii=False)


def generate(data, proofs, baseline):
    """Create checked decoding equalities and the executable certificate-boundary matrix."""
    source = [
        "import Dimacs", "open LRATDimacs",
        "set_option maxHeartbeats 8000000",
        "set_option maxRecDepth 10000",
        "def plain (text : String) : Option (Nat × List (List Int)) :=",
        "  (decode text).map (fun f => (f.bound, f.clauses.map ParsedClause.literals))",
    ]
    by_group = {"archived": [], "boundary": []}
    runtime_checks = {}
    observations = {}
    for name, text in data.items():
        expected = oracle(text)
        target = "none"
        if expected is not None:
            bound, rows = expected
            target = f"some ({bound}, {list(map(list, rows))})"
        check = f"decide (plain {lean_string(text)} = {target})"
        runtime_checks[name] = check
        if name.startswith("archive-"):
            by_group["archived"].append(check)
        if name in {"no-clauses", "clause-3-0", "row-permutation", "duplicated-literal", "non-ascii"}:
            by_group["boundary"].append(check)
        observations[name] = {"sha256": sha256(text.encode()).hexdigest(), "bytes": len(text.encode()),
                              "decoded": expected}
    theorem_names = []
    for group, checks in by_group.items():
        for index in range(0, len(checks), 16):
            expressions = ",\n  ".join(checks[index:index + 16])
            name = f"{group}_decode_{index // 16}"
            theorem_names.append(name)
            source += [f"theorem {name} : ([\n  {expressions}\n] : List Bool).all id = true := by decide",
                       f"#print axioms {name}"]
    source.append("def main : IO Unit := do")
    for name, check in runtime_checks.items():
        source.append(f'  IO.println ("decode_{name}," ++ toString ({check}))')
    for name, (query, certificate, _) in proofs.items():
        text = baseline["positive_inputs"][query]["cnf"]
        assert oracle(text) is not None
        wire = lean_string(certificate) if len(certificate) <= 4096 else (
            f"String.join (List.replicate 2000 {lean_string(baseline['positive_inputs']['unit']['certificate'])})")
        source.append(f'  IO.println ("{name}," ++ toString (verify {lean_string(text)} ({wire} : String).toUTF8))')
    malformed = {name: text for name, text in data.items()
                 if not name.startswith(("clause-", "archive-")) and oracle(text) is None}
    unit = lean_string(baseline["positive_inputs"]["unit"]["certificate"])
    for name, text in malformed.items():
        source.append(f'  IO.println ("cnf_{name}," ++ toString (verify {lean_string(text)} ({unit} : String).toUTF8))')
    return "\n".join(source) + "\n", observations, theorem_names, malformed


def lean_run(lean, root, name, args):
    """Run the Lean kernel or existing parser with warnings treated as errors."""
    reply = subprocess.run([lean, "-DwarningAsError=true", *args, f"{name}.lean"], cwd=root,
                           env=environ | {"LEAN_PATH": str(root)}, capture_output=True, text=True, timeout=110)
    assert reply.returncode == 0 and not reply.stderr, (name, reply.stdout[-5000:], reply.stderr)
    return reply.stdout.splitlines()


def main():
    """Bind the signed-row model and reproduce exact formula/certificate dispositions."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda raw: Path(raw).resolve(strict=True))
    lean = parser.parse_args().lean
    inputs = {path: exact(path) for name, path in MODULES.items() if name != "Dimacs"}
    for path in (BASELINE / "evidence.json", BASELINE / "check.py", TRACE / "evidence.json"):
        inputs[path] = exact(path)
    baseline = json.loads(inputs[BASELINE / "evidence.json"])
    trace = json.loads(inputs[TRACE / "evidence.json"])
    assert trace["lean_tool_sha256"] == sha256(lean.read_bytes()).hexdigest()
    helper = runpy.run_path(str(BASELINE / "check.py"))
    cases = input_cases(baseline)
    proofs = proof_cases(baseline, helper, trace)
    source, observations, theorem_names, malformed = generate(cases, proofs, baseline)
    counts = Counter("accepted" if oracle(text) is not None else "refused"
                     for name, text in cases.items() if name.startswith("clause-"))
    assert counts == {"accepted": 39, "refused": 198}
    model = MODULES["Dimacs"].read_bytes()
    with TemporaryDirectory(prefix="llmlang-lrat-dimacs-") as tmp:
        root = Path(tmp)
        for name, path in MODULES.items():
            (root / f"{name}.lean").write_bytes(model if name == "Dimacs" else inputs[path])
            lines = lean_run(lean, root, name, ["-o", f"{name}.olean"])
            if name == "Dimacs":
                rules = lines
        (root / "Cases.lean").write_text(source)
        results = lean_run(lean, root, "Cases", ["--run"])
    reports = [line for line in results if line.startswith("'")]
    outcomes = dict(line.split(",") for line in results if not line.startswith("'"))
    expected = trace["text_outcomes"] | {f"cnf_{name}": "false" for name in malformed}
    decoded_checks = {name: result for name, result in outcomes.items() if name.startswith("decode_")}
    proof_outcomes = {name: result for name, result in outcomes.items() if not name.startswith("decode_")}
    assert decoded_checks == {f"decode_{name}": "true" for name in cases}
    assert proof_outcomes == expected and len(rules) == 3 and len(reports) == len(theorem_names)
    assert all(line.startswith(f"'{name}' ") for name, line in zip(theorem_names, reports, strict=True))
    for line in rules + reports:
        _, marker, axioms = line.partition(" depends on axioms: [")
        if marker:
            assert axioms.endswith("]") and set(axioms[:-1].split(", ")) <= {"propext", "Classical.choice", "Quot.sound"}
        else:
            assert line.endswith(" does not depend on any axioms")
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(), "lean": trace["lean"],
        "lean_sha256": trace["lean_tool_sha256"], "decoder_sha256": sha256(model).hexdigest(),
        "inputs": {str(path.relative_to(ROOT)): sha256(blob).hexdigest() for path, blob in inputs.items()},
        "finite_line_counts": counts, "formula_cases": observations, "proof_outcomes": proof_outcomes,
        "matched_complete_decode_outcomes": len(decoded_checks),
        "fixture_sha256": sha256(source.encode()).hexdigest(), "rule_axioms": rules, "fixture_axioms": reports,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
