"""Check scalar predicate-transformer proofs against the pinned path semantics."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PATHS = HERE.parent / "NATIVE-VCG-PATHS-01/Paths.lean"
PIN = "476593d3fbfb856f378bd2292cc734c3f3363186"
LEAN_REVISION = "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9"
CLASSICAL = {
    "strongest_exact", "forward_backward", "forward_admits", "empty_assumption",
    "failure_after_write", "join_exact", "unguarded_join_admits_wrong_result",
}
BASE = {"weakest_exact", "matches_paths", "overflow_refuses_return_only"}


def main():
    """Compile both modules and enforce the complete expected theorem and axiom inventory."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda raw: Path(raw).resolve(strict=True))
    lean = parser.parse_args().lean
    version = subprocess.check_output([lean, "--version"], text=True, timeout=10).strip()
    assert "version 4.36.0" in version and LEAN_REVISION[:12] in version
    paths = PATHS.read_bytes()
    assert paths == subprocess.check_output(["git", "show", f"{PIN}:{PATHS.relative_to(ROOT)}"], cwd=ROOT)
    proof = (HERE / "Transformers.lean").read_bytes()
    with TemporaryDirectory(prefix="llmlang-vcg-transformers-") as path:
        directory = Path(path)
        (directory / "Paths.lean").write_bytes(paths)
        (directory / "Transformers.lean").write_bytes(proof)
        subprocess.run([lean, "-o", "Paths.olean", "Paths.lean"], cwd=directory,
                       capture_output=True, check=True, timeout=30)
        result = subprocess.run([lean, "Transformers.lean"], cwd=directory, env={"LEAN_PATH": path},
                                text=True, capture_output=True, check=True, timeout=30)
    assert not result.stderr, result.stderr
    axioms = {}
    for line in result.stdout.splitlines():
        match = re.fullmatch(r"'NativeVCGTransformers\.(\w+)' depends on axioms: \[(.*)\]", line)
        assert match, line
        theorem, dependencies = match.groups()
        assert theorem not in axioms
        axioms[theorem] = dependencies.split(", ")
    assert set(axioms) == BASE | CLASSICAL
    for name, dependencies in axioms.items():
        required = {"propext", "Quot.sound"}
        if name in CLASSICAL:
            required.add("Classical.choice")
        assert set(dependencies) == required, (name, dependencies)
    print(json.dumps({"base_revision": PIN, "python": platform.python_version(), "lean": version,
                      "lean_sha256": sha256(lean.read_bytes()).hexdigest(),
                      "path_module_sha256": sha256(paths).hexdigest(),
                      "proof_module_sha256": sha256(proof).hexdigest(), "theorems": axioms},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
