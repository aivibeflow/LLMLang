"""Try the kernel on the exact Bool equality produced in each detached reproduction."""
import json
from hashlib import sha256
from pathlib import Path
import os
import subprocess
import sys

from families import SITES

HERE = Path(__file__).resolve().parent
TEMPLATE = (HERE/"compare.lean.in").read_text()
work = Path(sys.argv[1]).resolve()
lib = Path(sys.argv[2]).resolve()/".lake/build/lib/lean"
env = dict(os.environ, LEAN_PATH=str(lib), LEAN_NUM_THREADS="1")
out = {}
for label, statement in SITES.items():
    source = TEMPLATE + f"theorem probe_{label} : {statement} := by native_decide\n#recheck probe_{label} as checked_{label}\n"
    path = work / "Compute.lean"
    path.write_text(source)
    proc = subprocess.run(["lean","-j1","-DwarningAsError=true","Compute.lean"], cwd=work,
                          env=env, timeout=300, capture_output=True, text=True)
    out[label] = dict(source_sha256=sha256(source.encode()).hexdigest(), proposition=statement,
                      exit=proc.returncode, stdout=proc.stdout, stderr=proc.stderr)
    (work/"kernel.json").write_text(json.dumps(out,indent=2,sort_keys=True))
    if "unknown" in proc.stdout or "unexpected token" in proc.stdout:
        raise RuntimeError(proc.stdout)
