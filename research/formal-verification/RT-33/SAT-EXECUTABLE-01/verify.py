"""Run with LEAN pointing at Lean 4.36.0, from this directory."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


lean = Path(os.environ["LEAN"]).resolve(strict=True)
if digest(lean) != "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00":
    raise RuntimeError("wrong Lean binary")
source = Path("Search.lean").read_text()
record = {"lean": digest(lean), "sources": {
    file: digest(Path(file)) for file in ["Search.lean", "Main.lean", "verify.py"]}}
mutations = {
    "branch": ("exact .sat (bind m i false)", "exact .sat (bind m i true)"),
    "descent": ("termination_by xs.length", "termination_by 0"),
    "checker": ("(valuations n).all fun m => !evalCNF d m", "true"),
}

with tempfile.TemporaryDirectory() as temp:
    def invoke(*args, cwd=None):
        result = subprocess.run([lean, *args], text=True, cwd=cwd,
                                env={**os.environ, "LEAN_PATH": temp},
                                stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        return result.returncode, result.stdout

    for key, args in [("kernel", ["-o", str(Path(temp) / "Search.olean"), "Search.lean"]),
                      ("executable", ["--run", "Main.lean"])]:
        code, output = invoke(*args)
        if code:
            raise RuntimeError(output)
        record[key] = output.splitlines()
        if key == "kernel":
            names = ["exactDPLL", "complete", "accepted", "checker_spec", "backjump",
                     "afterJump", "sameVerdict", "preserves", "refutation"]
            expected = [f"'Sat.{name}' depends on axioms: " +
                        ("[propext, Quot.sound]" if name == "checker_spec"
                         else "[propext, Classical.choice, Quot.sound]") for name in names]
            if record[key] != expected:
                raise RuntimeError(output)

    record["rejections"] = {}
    for name, (original, replacement) in mutations.items():
        if source.count(original) != 1:
            raise RuntimeError("mutation target changed")
        mutant = Path(temp) / "Mutant.lean"
        mutant.write_text(source.replace(original, replacement))
        code, output = invoke(mutant.name, cwd=temp)
        target = {"branch": "i false) m", "descent": "0 < 0",
                  "checker": "case none.mpr"}[name]
        if code != 1 or "error:" not in output or target not in output:
            raise RuntimeError(output)
        record["rejections"][name] = {"sha256": digest(mutant), "output": output.splitlines()}

print(json.dumps(record, sort_keys=True, indent=2))
