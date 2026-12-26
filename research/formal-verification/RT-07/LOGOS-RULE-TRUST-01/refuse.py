"""Retain kernel rejection when the proposed proof is refl false at an equality to true."""
from hashlib import sha256
from pathlib import Path
import json
import os
import subprocess
import sys
from families import SITES

here = Path(__file__).resolve().parent
work, logos = [Path(p).resolve() for p in sys.argv[1:]]
template = (here/"compare.lean.in").read_text()
assert template.count("(mkConst ``Bool.true)") == 1
template = template.replace("(mkConst ``Bool.true)", "(mkConst ``Bool.false)")
env = dict(os.environ, LEAN_PATH=str(logos/".lake/build/lib/lean"), LEAN_NUM_THREADS="1")
result = {}
for label, prop in SITES.items():
    source = template + f"theorem probe_{label} : {prop} := by native_decide\n#recheck probe_{label} as checked_{label}\n"
    (work/"Refuse.lean").write_text(source)
    run = subprocess.run(["lean","-j1","-DwarningAsError=true","Refuse.lean"],cwd=work,env=env,
                         text=True,capture_output=True, timeout=300)
    result[label] = dict(source=sha256(source.encode()).hexdigest(), exit=run.returncode, stdout=run.stdout,stderr=run.stderr)
print(json.dumps(result,indent=2,sort_keys=True))
