"""Bind the exact emitted path trees, including cells and tags, to checked canonical source semantics."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "dbf955c5beb7c09ada909129d14e8209fffec829"
RT = HERE.parent
MODULES = {
    "Paths": RT / "NATIVE-VCG-PATHS-01/Paths.lean",
    "Decoder": RT / "NATIVE-VIR-LEAN-DECODER-01/Decoder.lean",
    "Symbolic": RT / "NATIVE-VCG-SYMBOLIC-PATHS-01/Symbolic.lean",
    "Closure": HERE / "Closure.lean",
}
HIGH = 2**63 - 1


def previous(path):
    """Check the current copy against the exact published research input."""
    pinned = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert pinned == path.read_bytes()
    return pinned


def quote(text):
    """Restrict the embedded exact source spelling to its known ASCII lexical envelope."""
    assert text.isascii() and all(32 <= ord(char) < 127 for char in text)
    return json.dumps(text)


def term(tree):
    """Reconstruct one strictly typed expression from the retained artifact."""
    match tree:
        case "input":
            return "Term.input"
        case "entry_cell":
            return "Term.entryCell"
        case ["literal", value] if type(value) is int:
            return f"(Term.literal ({value}))"
        case ["add", left, right]:
            return f"(Term.add {term(left)} {term(right)})"
        case _:
            raise ValueError(tree)


def guard(tree, polarity):
    """Keep the exact comparison arguments and required truth value."""
    assert type(polarity) is bool
    match tree:
        case ["i64", expression]:
            check = f"Predicate.representable {term(expression)}"
        case ["eq" | "lt" as operation, left, right]:
            name = {"eq": "equal", "lt": "less"}[operation]
            check = f"Predicate.{name} {term(left)} {term(right)}"
        case _:
            raise ValueError(tree)
    return f"({check}, {str(polarity).lower()})"


def path(row):
    """Reconstruct a full path with ordered guards, terminal tag, result and final cell."""
    assert row.keys() == {"guard", "exit", "cell"}
    guards = ", ".join(guard(*pair) for pair in row["guard"])
    match row["exit"]:
        case ["returned", result]:
            exit = f"Exit.returned {term(result)}"
        case "overflow":
            exit = "Exit.overflow"
        case "assertion_failed":
            exit = "Exit.assertionFailed"
        case _:
            raise ValueError(row["exit"])
    return f"⟨[{guards}], {exit}, {term(row['cell'])}⟩"


def path_list(paths):
    """Produce the interpreted literal path list without sorting or normalization."""
    return "[" + ", ".join(map(path, paths)) + "]"


def compile(lean, work, filename):
    """Compile a module and only accept reviewed standard Lean axioms."""
    result = subprocess.run([lean, "-DwarningAsError=true", "-o", f"{filename}.olean", f"{filename}.lean"],
                            cwd=work, env={"LEAN_PATH": str(work)}, capture_output=True,
                            text=True, timeout=55)
    assert result.returncode == 0 and not result.stderr and "sorryAx" not in result.stdout, (
        filename, result.stdout, result.stderr)
    lines = result.stdout.splitlines()
    for line in lines:
        if line.endswith(" does not depend on any axioms"):
            continue
        _, marker, axioms = line.partition(" depends on axioms: [")
        assert marker and axioms.endswith("]") and set(axioms[:-1].split(", ")) <= {
            "propext", "Classical.choice", "Quot.sound",
        }, (filename, line)
    return lines


def fixture(stored, emitted):
    """Construct exact source and artifact equalities for three accepted captures and a refusal."""
    declarations = ["import Closure", "open NativeVCGPaths NativeVCGSymbolic VCGArtifactClosure",
                    "set_option maxRecDepth 2500"]
    audited, bindings = [], {}

    for name in ("guarded", "increment", "saturating"):
        binding = stored[name]["binding"]["binding"]
        paths = emitted[f"stored-{name}"]["paths"]
        sig, source = quote(binding["signature"]), quote(binding["source"])
        declarations += [
            f"def {name}Body : NativeVIRDecoder.Body :=",
            f"  (NativeVIRDecoder.decode {sig} {source}).getD (.direct .unchanged)",
            f"theorem {name}_decoded : NativeVIRDecoder.decode {sig} {source} = some {name}Body := by rfl",
            f"def {name}Paths : List SymbolicPath := {path_list(paths)}",
            f"theorem {name}_bind : {name}Paths = symbolicPaths (NativeVIRDecoder.lowerBody {name}Body) .entryCell := by rfl",
            f"theorem {name}_full (entry : State) :",
            f"    choose {name}Paths entry = [NativeVIRDecoder.meaning {name}Body entry] := by",
            f"  rw [{name}_bind]",
            f"  exact decoded_symbolic_exact {sig} {source} {name}Body {name}_decoded entry",
            f"theorem {name}_sound (entry : State) (post : Observation → Prop) :",
            f"    (∀ outcome ∈ choose {name}Paths entry, post outcome) ↔ post (NativeVIRDecoder.meaning {name}Body entry) :=",
            f"  artifact_sound {sig} {source} {name}Body {name}_decoded {name}Paths {name}_bind entry post",
        ]
        audited.extend(f"{name}_{suffix}" for suffix in ("decoded", "bind", "full", "sound"))
        bindings[name] = {"source": binding, "path_count": len(paths)}

    refused = stored["division"]["binding"]
    assert emitted["stored-division"] == {"case": "stored-division", "refused": True}
    sig, source = quote(refused["signature"]), quote(refused["source"])
    declarations.append(f"theorem division_refused : NativeVIRDecoder.decode {sig} {source} = none := by rfl")
    audited.append("division_refused")

    increment = emitted["stored-increment"]["paths"]
    no_overflow = increment[:-1]
    bad_cell = deepcopy(increment)
    bad_cell[-1]["cell"] = "input"
    wrong_tag = deepcopy(increment)
    wrong_tag[-1]["exit"] = "assertion_failed"
    state = f"⟨{HIGH}, 17⟩"
    for name, mutant in (("dropped_overflow", no_overflow), ("lost_cell", bad_cell), ("wrong_tag", wrong_tag)):
        declarations.append(
            f"theorem {name} : choose {path_list(mutant)} {state} ≠ choose incrementPaths {state} := by decide")
        audited.append(name)

    declarations.extend(f"#print axioms {name}" for name in audited)
    return "\n".join(declarations) + "\n", audited, bindings


def main():
    """Compile the exact modules, retained trees and scope controls and archive their statements."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda raw: Path(raw).resolve(strict=True))
    lean = parser.parse_args().lean
    stored_path = RT / "NATIVE-VIR-SPG-01/evidence.json"
    emitted_path = RT / "NATIVE-VCG-SYMBOLIC-PATHS-01/evidence.json"
    pinned_modules = [path for name, path in MODULES.items() if name != "Closure"]
    input_paths = {path: previous(path) for path in (stored_path, emitted_path, *pinned_modules)}
    stored = json.loads(input_paths[stored_path])["subjects"]
    artifact = json.loads(input_paths[emitted_path])
    assert artifact["inputs"]["stored"] == sha256(input_paths[stored_path]).hexdigest()
    assert sha256(lean.read_bytes()).hexdigest() == artifact["lean_sha256"]
    emitted = {row["case"]: row for row in artifact["emitted"]}
    source, audited, bindings = fixture(stored, emitted)
    with TemporaryDirectory(prefix="llmlang-vcg-complete-artifact-") as tmp:
        work = Path(tmp)
        for name, path in MODULES.items():
            blob = input_paths[path] if name != "Closure" else path.read_bytes()
            (work / f"{name}.lean").write_bytes(blob)
            if name == "Closure":
                closure_audits = compile(lean, work, name)
            else:
                compile(lean, work, name)
        (work / "Fixtures.lean").write_text(source)
        fixture_audits = compile(lean, work, "Fixtures")
    assert len(closure_audits) == 3 and len(fixture_audits) == len(audited)
    assert all(line.startswith(f"'{name}' ") for name, line in zip(audited, fixture_audits, strict=True))
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(), "lean": artifact["lean"],
        "lean_sha256": artifact["lean_sha256"], "bindings": bindings,
        "inputs": {str(path.relative_to(ROOT)): sha256(blob).hexdigest() for path, blob in input_paths.items()},
        "closure_sha256": sha256(MODULES["Closure"].read_bytes()).hexdigest(),
        "closure_axioms": closure_audits, "fixture_axioms": fixture_audits,
        "fixture_source": source, "fixture_sha256": sha256(source.encode()).hexdigest(),
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
