"""Inspect the conditional proof from disk, and force application at a changed conclusion."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from audit import PRIOR, STANDARD
from imported import declarations

assert __debug__
repo, out = (Path(p).resolve() for p in sys.argv[1:])
module = "Cpc.Proofs.Closed.IsClosedRec"
rel = Path(*module.split(".")).with_suffix(".lean")
target = "smtx_typeof_uop_eo_list_cons_apply_eq_none"
data = json.loads((out/"results.json").read_bytes())
native,kernel = [data[name]["report"] for name in ("native","kernel")]
assert native["statement"] == kernel["statement"] and native["root"] == kernel["root"] == target
assert "type_has_no_none_components" in native["statement"]
assert not kernel["native"] and set(kernel["assumptions"])<=STANDARD
prefix = "_private."+module+".0."+target+"."
expected = {n for n in json.loads(PRIOR.read_bytes())["verdict_native_axioms"] if n.startswith(prefix)}
actual = {row["name"] for row in native["native"]}
assert len(expected)==len(native["native"])==len(actual)==167 and set(native["assumptions"])-STANDARD==actual
assert all(name.startswith(prefix) for name in actual)
comparison = dict(matched=sorted(expected & actual),missing=sorted(expected-actual),extra=sorted(actual-expected))
text = (out/"native"/rel).read_text()
assert text.replace("native_decide","decide +kernel") == (out/"kernel"/rel).read_text()
assert text.count("native_decide")==1
signature = text.split("theorem "+target,1)[1].split(":=\nby",1)[0]
assert signature.endswith("SmtType.None ")
controls = {}
for name in ("native","kernel"):
    with TemporaryDirectory() as scratch:
        work = Path(scratch)
        (work/"Cpc/Proofs").mkdir(parents=True)
        for obj in (repo/".lake/build/lib/lean/Cpc").iterdir():
            if obj.name!="Proofs":
                (work/"Cpc"/obj.name).symlink_to(obj)
        (work/"Cpc/Proofs/Closed").symlink_to(out/name/"Cpc/Proofs/Closed")
        if name=="native":
            all_rows=declarations(work,[work],module)
            rows=[r for r in all_rows if r["name"] in actual]
            assert len(rows)==167 and all(r["module"]==module for r in rows)
            for left,right in zip(sorted(native["native"],key=lambda r:r["name"]),rows,strict=True):
                assert left["name"]==right["name"] and left["constants"]==right["constants"]
                assert right["kernel"]==dict(dependencies=left["checked"]) and set(left["checked"])<=STANDARD
                assert left["claim"]==right["claim"].replace("SmtEval.","")
            continue
        for label,result in [("same","None"),("altered","Int")]:
            source = f"module\nimport all {module}\nopen Eo SmtEval Smtm\nexample"+signature.removesuffix("None ")+result+" :=\n  "+target+" term_type_has_no_none_components_of_non_none hForall hExists v vs body\n"
            (work/"Control.lean").write_text(source)
            proc = subprocess.run(["lean","-j1","-DwarningAsError=true","Control.lean"],cwd=work,
                       env=dict(os.environ,LEAN_PATH=str(work)),text=True,capture_output=True,timeout=300)
            if label=="same":
                assert proc.returncode==0,proc
            else:
                assert proc.returncode==1 and "Type mismatch" in proc.stdout and target in proc.stdout,proc
            controls[label]=dict(source=source,exit=proc.returncode,stdout=proc.stdout,stderr=proc.stderr)
print(json.dumps(dict(controls=controls,imported=all_rows,archive=comparison),indent=2,sort_keys=True))
if expected != actual:
    raise SystemExit("conditional projection differs from archived dependency roster")
