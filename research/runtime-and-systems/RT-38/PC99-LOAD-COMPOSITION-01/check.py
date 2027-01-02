"""Check the conditional PC99 load relation against exact published layout metadata."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "c85c8a892d035670601ee456259013083dc5a555"
RT = HERE.parent


def exact(path):
    """Read archived dependencies and reject changes to pinned local bytes."""
    blob = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert blob == path.read_bytes()
    return blob


def fixtures(build, observed):
    """Generate independently elaborated address, bound and mutation checks."""
    lines = ["import Load", "open PC99Load X64Image"]
    facts = []

    def example(name, proposition, proof="by decide"):
        """Append a checked fixture fact and its axiom audit."""
        lines.extend((f"theorem {name} : {proposition} := {proof}", f"#print axioms {name}"))
        facts.append(name)

    for profile, run in observed["profiles"].items():
        name = profile.replace("-", "_")
        recorded = build["profiles"][profile]
        assert run["media"]["kernel_sha256"] == recorded["elf_sha256"]
        size = recorded["elf_bytes"]
        segments = run["segments"]
        refs = [f"{name}_{i}" for i in range(3)]
        assert len(segments) == len(refs)
        for item, ref in zip(segments, refs, strict=True):
            values = [item[key] for key in ("offset", "virtual", "physical", "file_bytes", "memory_bytes")]
            lines.append(f"def {ref} : Segment := ⟨{', '.join(map(str, values))}⟩")
        args = " ".join(refs)
        example(f"{name}_ordered", f"ordered {args}", "by unfold ordered; decide")
        for item, ref in zip(segments, refs, strict=True):
            p, n = item["physical"], item["file_bytes"]
            example(f"{ref}_file_bound", f"{ref}.offset + {ref}.fileSize ≤ {size}")
            example(f"{ref}_prefix", f"combined {args} {p} = some (some {item['offset']})")
            example(f"{ref}_tail", f"combined {args} {p + n} = some none")
        a, b, c = refs
        first_end = segments[0]["physical"] + segments[0]["memory_bytes"]
        last_end = segments[-1]["physical"] + segments[-1]["memory_bytes"]
        example(f"{name}_gap", f"combined {args} {first_end} = none")
        example(f"{name}_end_excluded", f"combined {args} {last_end} = none")
        example(f"{name}_swapped_refused", f"¬ordered {b} {a} {c}", "by unfold ordered; decide")
        example(f"{name}_overlap_refused",
                f"¬ordered {a} {{ {b} with physicalBase := {first_end - 1} }} {c}",
                "by unfold ordered; decide")
        last_offset = size - segments[-1]["file_bytes"] + 1
        example(f"{name}_extent_refused",
                f"¬({{ {c} with offset := {last_offset} }}.offset + {c}.fileSize ≤ {size})")
    return "\n".join(lines) + "\n", facts


def main():
    """Run the pinned Lean checker and retain all generated fixture proof audits."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("scratch", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    old = RT / "X64-ELF-CLOSURE-01/Layout.lean"
    prior = RT / "SEL4-X64-LOADER-MATERIAL-01/evidence.json"
    build = RT / "SEL4-X64-BUILD-SCOPE-01/evidence.json"
    paths = (old, prior, build)
    inputs = {str(path.relative_to(ROOT)): sha256(exact(path)).hexdigest() for path in paths}
    source, expected = fixtures(json.loads(exact(build)), json.loads(exact(prior)))
    with TemporaryDirectory(prefix="load-composition-", dir=args.scratch) as path:
        root = Path(path)
        (root / "Layout.lean").write_bytes(exact(old))
        (root / "Load.lean").write_bytes((HERE / "Load.lean").read_bytes())
        (root / "Fixture.lean").write_text(source, encoding="utf-8")
        outputs = {}
        for target in ("Layout", "Load", "Fixture"):
            cmd = [args.lean, "-o", f"{target}.olean", f"{target}.lean"]
            result = subprocess.run(cmd, cwd=root, capture_output=True, check=True,
                                    env={"LC_ALL": "C", "LEAN_PATH": "."}, text=True)
            assert not result.stderr
            outputs[target] = result.stdout.splitlines()
    assert len(outputs["Fixture"]) == len(expected)
    assert all(row.startswith(f"'{fact}' ") for row, fact in zip(outputs["Fixture"], expected, strict=True))
    assert not any("sorryAx" in row for output in outputs.values() for row in output)
    version = subprocess.check_output([args.lean, "--version"], text=True).strip()
    print(json.dumps({"pin": PIN, "inputs": inputs, "lean": version, "theorem_audits": outputs,
                      "lean_sha256": sha256(args.lean.read_bytes()).hexdigest(),
                      "model_sha256": sha256((HERE / "Load.lean").read_bytes()).hexdigest(),
                      "fixture_sha256": sha256(source.encode()).hexdigest()}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
