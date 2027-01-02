"""Check typed symbolic path emission against two prior independent observation cohorts."""

import argparse
from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "a40857ed37972371d4dd6cf39891b927049f35f4"
PATHS = HERE.parent / "NATIVE-VCG-PATHS-01"
DECODER = HERE.parent / "NATIVE-VIR-LEAN-DECODER-01/Decoder.lean"
STORED = HERE.parent / "NATIVE-VIR-SPG-01/evidence.json"
LOW, HIGH = -(1 << 63), (1 << 63) - 1
REFERENCE = {
    "increment": "increment", "bounded": "boundedIncrement", "assertion": "checkedAssertion",
    "excluded": "excludedIncrement", "pair": "loweredPair", "post-assertion": "postCheck",
}
THEOREMS = {
    "expr_exact": "propext", "test_exact": "propext", "symbolic_exact": "propext, Quot.sound",
    "closed": "propext, Quot.sound", "admitted": "propext, Quot.sound", "count_exact": "propext",
}


def exact(path):
    """Read an earlier input at the immutable checkpoint and check the local copy."""
    raw = path.read_bytes()
    assert raw == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return raw


def evaluate(term, value, cell):
    """Evaluate the exact serialized symbolic integer term without Lean."""
    match term:
        case "input":
            return value
        case "entry_cell":
            return cell
        case ["literal", int(literal)]:
            return literal
        case ["add", left, right]:
            return evaluate(left, value, cell) + evaluate(right, value, cell)
        case _:
            raise ValueError(term)


def predicate(expression, value, cell):
    """Interpret the transport's typed comparison or finite-width guard."""
    match expression:
        case ["i64", term]:
            return LOW <= evaluate(term, value, cell) <= HIGH
        case ["eq", left, right]:
            return evaluate(left, value, cell) == evaluate(right, value, cell)
        case ["lt", left, right]:
            return evaluate(left, value, cell) < evaluate(right, value, cell)
        case _:
            raise ValueError(expression)


def selected(paths, value, cell):
    """Reconstruct the entire ordered selected observation list and final cells."""
    result = []
    for path in paths:
        assert set(path) == {"exit", "cell", "guard"}
        if all(predicate(test, value, cell) is expected for test, expected in path["guard"]):
            final = evaluate(path["cell"], value, cell)
            match path["exit"]:
                case ["returned", term]:
                    result.append(("returned", evaluate(term, value, cell), final))
                case "overflow" | "assertion_failed" as outcome:
                    result.append((outcome.replace("_", "-"), 0, final))
                case other:
                    raise ValueError(other)
    return result


def compare(paths, reference, stored):
    """Compare archived reference rows and exact stored-body probes against the emitted JSON."""
    observed = Counter()
    for row in reference["sample_csv_rows"]:
        name, source, cell, total, number, outcome, returned, final = row.split(",")
        assert len(paths[name]) == int(total)
        actual = selected(paths[name], int(source), int(cell))
        assert actual == ([] if int(number) == 0 else [(outcome, int(returned), int(final))]), row
        observed[outcome] += 1
    assert observed == reference["sample_outcome_counts"]
    probes = 0
    for name, record in stored["subjects"].items():
        if name == "division":
            continue
        for source, expected in record["all_model_probes"]:
            if expected[0] == "ArithmeticOverflow":
                required = ("overflow", 0, 17)
            else:
                unchanged = name == "guarded" and source < 0 or name == "saturating" and source == HIGH
                required = ("returned", expected[1], 17 if unchanged else expected[1])
            assert selected(paths[f"stored-{name}"], source, 17) == [required]
            probes += 1
    assert probes == 30
    increment = paths["increment"][:-1]
    assert selected(increment, HIGH, 17) == []
    assert selected(paths["increment"], HIGH, 17) == [("overflow", 0, 17)]
    assert selected(increment, 0, 17) == selected(paths["increment"], 0, 17)
    wrong_cell = deepcopy(paths["post-assertion"])
    for path in wrong_cell:
        if path["exit"] == "assertion_failed":
            path["cell"] = "entry_cell"
    assert selected(wrong_cell, 0, 17) == [("assertion-failed", 0, 17)]
    assert selected(paths["post-assertion"], 0, 17) == [("assertion-failed", 0, 1)]
    return {"reference_rows": sum(observed.values()), "reference_outcomes": observed, "stored_probes": probes,
            "controls": {"dropped_overflow": "lost-overflow", "reset_error_cell": "incorrect-final-cell"}}


def lean_run(lean, work, name, options=()):
    """Run one exact source module or the candidate emitter with warnings treated as errors."""
    result = subprocess.run([lean, "-DwarningAsError=true", *options, name],
                            cwd=work, env={"LEAN_PATH": str(work)}, capture_output=True, text=True, timeout=45)
    assert result.returncode == 0 and not result.stderr, (name, result.stdout, result.stderr)
    return result.stdout


def main():
    """Compile the generic proof, emit actual fixtures and independently replay their JSON."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda raw: Path(raw).resolve(strict=True))
    lean = parser.parse_args().lean
    version = subprocess.check_output([lean, "--version"], text=True, timeout=10).strip()
    assert "version 4.36.0" in version and "611c117bfaf7" in version
    modules = {"Paths": exact(PATHS / "Paths.lean"), "Decoder": exact(DECODER),
               "Symbolic": (HERE / "Symbolic.lean").read_bytes(), "Emit": (HERE / "Emit.lean").read_bytes()}
    reference, stored = exact(PATHS / "evidence.json"), exact(STORED)
    earlier = json.loads(stored)
    fixture = ["import Emit", "open NativeVCGPaths NativeVCGSymbolicEmit", "def emitFixture : IO Unit := do"]
    for name, program in REFERENCE.items():
        fixture.append(f"  emit {json.dumps(name)} {program}")
    for name, record in earlier["subjects"].items():
        binding = record["binding"]
        actual = binding.get("binding", binding)
        fixture.append(f"  emitStored {json.dumps(f'stored-{name}')} "
                       f"{json.dumps(actual['signature'])} {json.dumps(actual['source'])}")
    fixture.append("#eval emitFixture")
    with TemporaryDirectory(prefix="llmlang-typed-symbolic-") as work:
        root = Path(work)
        for name, material in modules.items():
            (root / f"{name}.lean").write_bytes(material)
            output = lean_run(lean, root, f"{name}.lean", ("-o", f"{name}.olean"))
            if name == "Symbolic":
                assert output.splitlines() == [
                    f"'NativeVCGSymbolic.{key}' depends on axioms: [{value}]" for key, value in THEOREMS.items()
                ], output
        (root / "Cases.lean").write_text("\n".join(fixture) + "\n")
        wire = lean_run(lean, root, "Cases.lean")
    emitted = [json.loads(line) for line in wire.splitlines()]
    assert [row["case"] for row in emitted] == [*REFERENCE, *(f"stored-{name}" for name in earlier["subjects"])]
    assert [row for row in emitted if row.get("refused")] == [{"case": "stored-division", "refused": True}]
    paths = {row["case"]: row["paths"] for row in emitted if "paths" in row}
    print(json.dumps({
        "revision": PIN, "python": platform.python_version(), "lean": version,
        "lean_sha256": sha256(lean.read_bytes()).hexdigest(), "wire_sha256": sha256(wire.encode()).hexdigest(),
        "inputs": {name: sha256(material).hexdigest() for name, material in
                   (modules | {"reference": reference, "stored": stored}).items()},
        "axioms": THEOREMS, "emitted": emitted, "replay": compare(paths, json.loads(reference), earlier),
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
