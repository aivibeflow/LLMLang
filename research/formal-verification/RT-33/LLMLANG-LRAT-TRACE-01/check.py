"""Check full bounded certificate-stream soundness and exact prior certificate fixtures."""

import argparse
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "39e028609fe7d8665543f0238d720fbf2971e2e0"
PRIOR = HERE.parent / "LRAT-CHECKER-BASELINE-01"
NATIVE = HERE.parent / "LLMLANG-LRAT-ORDERED-01"


def exact(path):
    """Read exact prior local source and evidence inputs."""
    data = path.read_bytes()
    assert data == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return data


def code(literals):
    """Compute the independent base-three literal encoding used in the named fixtures."""
    return sum(3 ** (abs(lit) - 1) * (2 if lit > 0 else 1) for lit in literals)


def fixture_source(helper, baseline, native):
    """Build exact encoded formula and checked action witnesses from the two prior receipts."""
    source = ["import Wire", "open LRATTrace LRATTraceWire", "open Std.Tactic.BVDecide"]
    script = ["def main : IO Unit := do"]
    positive = {name: row["certificate"] for name, row in baseline["positive_inputs"].items() if "certificate" in row}
    _, controls = helper["proof_source"](positive)
    reordered = positive["four"].replace("7 0 6 5 2 0\n", "7 0 2 6 5 0\n")
    cases = ({name: (name, proof, "checked") for name, proof in positive.items()} | controls |
             {"order_only": ("four", reordered, "checker-refused")})
    for name, row in baseline["positive_inputs"].items():
        bound, formula = helper["FORMULAS"][name]
        assert row["cnf"] == helper["dimacs"](bound, formula)
        raw_formula = str([list(clause) for clause in formula])
        encoded = str([code(clause) for clause in formula])
        source.extend([
            f"def formula_{name} : List Clause := {encoded}",
            f"theorem encoding_{name} : ({raw_formula} : List (List Int)).mapM (encode {bound}) = "
            f"some formula_{name} := by decide",
            f"#print axioms encoding_{name}",
        ])
        if name in positive:
            actions = helper["actions"](positive[name])
            source.extend([
                f"def proof_{name} : Array LRAT.IntAction := {actions}",
                f"theorem actions_{name} : verifyActions {bound} formula_{name} proof_{name} = true := by decide",
                f"#print axioms actions_{name}",
                f"theorem checked_{name} (v : Valuation) "
                f"(all : ∀ c ∈ formula_{name}, LRATOrdered.satisfies c.val v.val = true) : False :=",
                f"  verified_actions_sound {bound} formula_{name} proof_{name} actions_{name} v all",
                f"#print axioms checked_{name}",
            ])
    for name, (formula, proof, expected) in cases.items():
        assert native["standard_reference"][name] == expected
        for profile in native["profiles"].values():
            assert profile["certificate_outcomes"][name]["proof_sha256"] == sha256(proof.encode()).hexdigest()
            assert profile["certificate_outcomes"][name]["status"] == expected
        bound, _ = helper["FORMULAS"][formula]
        text = json.dumps(proof) if len(proof) <= 4096 else f"String.join (List.replicate 2000 {json.dumps(positive['unit'])})"
        script.append(f"  IO.println s!\"{name},{{verifyText {bound} formula_{formula} ({text} : String).toUTF8}}\"")
    return "\n".join(source + script) + "\n", cases


def execute(lean, root, name, arguments=()):
    """Check a module or run the bounded fixture with warnings treated as errors."""
    result = subprocess.run([lean, "-DwarningAsError=true", *arguments, name],
                            cwd=root, env=environ | {"LEAN_PATH": str(root)},
                            text=True, capture_output=True, timeout=120)
    assert result.returncode == 0 and not result.stderr, (name, result.stdout, result.stderr)
    return result.stdout.splitlines()


def main():
    """Compile and audit the abstract stream proof, typed bindings and text-check agreement."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda raw: Path(raw).resolve(strict=True))
    lean = parser.parse_args().lean
    version = subprocess.check_output([lean, "--version"], text=True, timeout=10).strip()
    assert "version 4.36.0" in version and "611c117bfaf7" in version
    modules = {"Ordered": exact(NATIVE / "Ordered.lean"), "Strict": exact(PRIOR / "Strict.lean"),
               **{name: (HERE / f"{name}.lean").read_bytes() for name in ("Trace", "Wire")}}
    baseline, native = exact(PRIOR / "evidence.json"), exact(NATIVE / "evidence.json")
    old_runner = exact(PRIOR / "check.py")
    fixtures, corpus = fixture_source(runpy.run_path(str(PRIOR / "check.py")), json.loads(baseline), json.loads(native))
    with TemporaryDirectory(prefix="llmlang-lrat-stream-") as directory:
        root = Path(directory)
        generic = []
        for name, material in modules.items():
            (root / f"{name}.lean").write_bytes(material)
            generic.extend(execute(lean, root, f"{name}.lean", ("-o", f"{name}.olean")))
        (root / "Cases.lean").write_text(fixtures)
        stream = execute(lean, root, "Cases.lean", ("--run",))
    outcomes = dict(line.split(",") for line in stream if not line.startswith("'"))
    fixture_theorems = [line for line in stream if line.startswith("'")]
    expected = {name: str(status == "checked").lower() for name, (_, _, status) in corpus.items()}
    assert outcomes == expected and len(fixture_theorems) == 11
    for row in generic + fixture_theorems:
        if "depends on axioms: " in row:
            assert set(row.split("[", 1)[1].rstrip("]").split(", ")) <= {"propext", "Classical.choice", "Quot.sound"}, row
        else:
            assert row.endswith("does not depend on any axioms"), row
    print(json.dumps({
        "base_revision": PIN, "python": platform.python_version(), "lean": version,
        "lean_tool_sha256": sha256(lean.read_bytes()).hexdigest(), "fixture_sha256": sha256(fixtures.encode()).hexdigest(),
        "inputs": {name: sha256(data).hexdigest() for name, data in (modules | {
            "native_receipt": native, "baseline_receipt": baseline, "baseline_runner": old_runner}).items()},
        "generic_theorems": generic, "fixture_theorems": fixture_theorems, "text_outcomes": outcomes,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
