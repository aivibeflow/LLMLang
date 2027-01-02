"""Inspect only the new 4.34 proof closure. Keep controls out of the checked library."""
import json
import os
from pathlib import Path
import shutil
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0,str(HERE.parent/"LOGOS-BINDING-GATE-01"))
os.environ.update(CPC=str(Path(sys.argv[2]).resolve()),LEAN=shutil.which("lean"))
import run as prior

assert __debug__
work = prior.WORK
assert work == Path(sys.argv[1]).resolve()
trace = json.loads((work/"trace.json").read_bytes())
modules = [Path(r["args"][-1]).stem for r in trace["steps"] if "-o" in r["args"]]
assert len(set(modules)) == len(modules) == 20
rows = prior.inspect(modules)
assert rows and prior.eligible(rows)
controls = {}
for name, body in {
    "Unused": "axiom unused : False",
    "Wrapped": "axiom postulate : False\ntheorem unsound : False := postulate",
    "Sorry": "theorem unfinished : False := by sorry",
    "Admitted": "theorem incomplete : False := by admit",
    "Native": "theorem computed : (List.range 20).length = 20 := by native_decide",
    "Hidden": "private theorem hidden : (List.range 20).length = 20 := by native_decide",
    "Allowed": "theorem computed : (List.range 20).length = 20 := by decide +kernel"
}.items():
    path = work/(name+".lean")
    path.write_text("import Lean\n"+body+"\n")
    build = prior.invoke("-o", name+".olean",path.name)
    declarations = [] if build["exit"] else prior.inspect([name])
    eligible = bool(declarations) and prior.eligible(declarations)
    assert eligible == (name=="Allowed"), (name,build,declarations)
    if name in ("Sorry","Admitted"):
        assert build["exit"] == 1 and "uses `sorry`" in build["output"],build
    else:
        assert build["exit"] == 0 and declarations,build
    controls[name] = dict(source=path.read_text(),build=build,declarations=declarations,eligible=eligible)
print(json.dumps(dict(modules=modules,declarations=rows,controls=controls),indent=2,sort_keys=True))
