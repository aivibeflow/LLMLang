"""Reject archive drift and use the real projected term at a changed statement."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from audit import PRIOR, STANDARD, sha

assert __debug__
logos,out = (Path(p).resolve() for p in sys.argv[1:])
module = "Cpc.Proofs.Rules.Bool_not_ite_elim"
target = "typeof_args_of_prog_bool_not_ite_elim_bool"
root = f"_private.{module}.0.{target}"
names = {n for n in json.loads(PRIOR.read_bytes())["verdict_native_axioms"] if n.startswith(root+".")}
assert len(names)==601
native,kernel = (json.loads((out/(v+".json")).read_bytes()) for v in ("native","kernel"))
assert native["root"] == kernel["root"] == root
assert native["statement"] == kernel["statement"]
assert set(native["assumptions"]) - STANDARD == names
assert len(native["native"]) == len(names) and {r["name"] for r in native["native"]} == names
for r in native["native"]:
    assert r["claim"] == "decide (__eo_typeof Term.Stuck ≠ Term.Bool) = true"
    assert set(r["checked"]) <= STANDARD
assert not kernel["native"] and set(kernel["assumptions"]) <= STANDARD
path = Path(*module.split(".")).with_suffix(".lean")
sources = [(out/v/path).read_bytes() for v in ("native","kernel")]
assert sources[0].replace(b"native_decide",b"decide +kernel") == sources[1]
assert [sha(s) for s in sources] == [native["sha256"],kernel["sha256"]]
header = "".join((logos/path).read_text().splitlines(True)[72:76])
assert header.endswith("Term.Bool := by\n")
with TemporaryDirectory() as tmp:
    merged = Path(tmp)
    for directory in (out/"kernel", logos/".lake/build/lib/lean"):
        for obj in (directory/"Cpc").rglob("*"):
            if obj.is_file():
                link = merged/obj.relative_to(directory)
                link.parent.mkdir(parents=True,exist_ok=True)
                link.symlink_to(obj)
    controls = {}
    for label,term in [("same","Bool"),("changed","Stuck")]:
        source = f"module\nimport all {module}\nopen Eo\n"+header.replace(
            "private theorem "+target,"example").removesuffix("Term.Bool := by\n")+f"Term.{term} :=\n  {target} c1 x1 y1\n"
        (merged/"Control.lean").write_text(source)
        run = subprocess.run(["lean","-j1","-DwarningAsError=true","Control.lean"],cwd=merged,
            env=dict(os.environ,LEAN_PATH=str(merged)),timeout=300,text=True,capture_output=True)
        if label=="same":
            assert run.returncode==0, run
        else:
            assert run.returncode==1 and "Type mismatch" in run.stdout and target in run.stdout,run
        controls[label] = dict(source=source,exit=run.returncode,stdout=run.stdout,stderr=run.stderr)
print(json.dumps(controls,indent=2,sort_keys=True))
