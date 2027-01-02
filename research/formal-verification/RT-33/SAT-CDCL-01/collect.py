"""Capture fresh Lean diagnostics and raw CLI observations, never read a verdict."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile

lean = Path(os.environ["LEAN"]).resolve(strict=True)
reference = Path("../SAT-EXECUTABLE-01/Search.lean")
sources = [reference, Path("CDCL.lean"), Path("Watches.lean"), Path("Main.lean")]
mutants = {
    "learning": ("match probe d (i::tail)", "match probe d (i::j::tail)"),
    "termination": ("termination_by (pool d).length", "termination_by 0"),
    "trace": ("⟨ds, i::cut.retained, keep⟩ :: result.events",
              "⟨ds, [], keep⟩ :: result.events"),
}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


record = {"lean": digest(lean), "files": {str(p): digest(p) for p in sources},
          "protocol": "944be025ea8410f39496ab6daf91c31becf9436f",
          "extension": "c3547f544871012cf58fc4400b842ad7e22d6f13"}
with tempfile.TemporaryDirectory() as temp:
    def invoke(*args, cwd=None):
        res = subprocess.run([lean, *args], text=True, cwd=cwd,
                             env={**os.environ, "LEAN_PATH": temp},
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        return [res.returncode, res.stdout.splitlines()]

    for path in sources[:-1]:
        record[path.stem] = invoke("-o", Path(temp) / path.with_suffix(".olean").name,
                                   path.name, cwd=path.parent)
    record["runner"] = invoke("--run", "Main.lean")
    source = Path("CDCL.lean").read_text()
    for name, (old, new) in mutants.items():
        if source.count(old) != 1:
            raise RuntimeError(name)
        mutant = Path(temp) / "Mutant.lean"
        mutant.write_text(source.replace(old, new))
        record[name] = [digest(mutant), *invoke(mutant.name, cwd=temp)]

print(json.dumps(record, sort_keys=True, indent=2))
