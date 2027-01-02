"""Read actual imported declarations. Never treat a reconstructed proof as the upstream axiom."""
from pathlib import Path
import importlib.util
import json
import os
import subprocess
import sys
from tempfile import TemporaryDirectory

from audit import HERE, PRIOR, STANDARD
from inventory import inventory

MODEL = HERE.parents[2]/"PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/upstream-model/replay.py"
spec = importlib.util.spec_from_file_location("model",MODEL)
model = importlib.util.module_from_spec(spec)
spec.loader.exec_module(model)
TEMPLATE = (HERE/"Imported.lean.in").read_text()
EXPECTED = set(json.loads(PRIOR.read_bytes())["verdict_native_axioms"])


def batch(directory,paths,modules):
    file = directory/"Inspect.lean"
    imports = "\n".join("import all "+name for name in modules)
    if "Cpc.Proofs.Translation.Datatypes" in modules:
        imports += "\nimport all Cpc.SmtEval\nimport all Cpc.SmtSyntax\nimport all Cpc.SmtTyping\nimport all Cpc.Spec"
    file.write_text(TEMPLATE.replace("IMPORTS",imports).replace("ORIGINS",json.dumps(modules)))
    proc = subprocess.run(["lean","-j1","-DwarningAsError=true",file.name],cwd=directory,
                          env=dict(os.environ,LEAN_PATH=os.pathsep.join(map(str,paths)),LEAN_NUM_THREADS="1"),
                          text=True,capture_output=True,timeout=300)
    if proc.returncode or proc.stderr:
        raise RuntimeError((proc.returncode,proc.stdout[-1000:],proc.stderr[-1000:]))
    entries = sorted(map(json.loads,proc.stdout.splitlines()),key=lambda r:r["name"])
    return entries


def declarations(directory,paths,module):
    return batch(directory,paths,[module])


def read(directory,paths,module):
    entries = declarations(directory,paths,module)
    names = {r["name"] for r in entries}
    prefix = "_private."+module+".0."
    expected = {n for n in EXPECTED if n.startswith(prefix)}
    assert expected and expected <= names and len(entries)==len(names)
    assert all(r["module"]==module for r in entries)
    return entries


def projected(repo,path):
    module = "Cpc.Proofs.Rules.Bool_not_ite_elim"
    with TemporaryDirectory() as scratch:
        temp = Path(scratch)
        runtime = repo/".lake/build/lib/lean/Cpc"
        (temp/"Cpc/Proofs").mkdir(parents=True)
        for obj in runtime.iterdir():
            if obj.name!="Proofs":
                (temp/"Cpc"/obj.name).symlink_to(obj)
        (temp/"Cpc/Proofs/Rules").symlink_to(path/"native/Cpc/Proofs/Rules")
        rows = read(temp,[temp],module)
    native = json.loads((path/"native.json").read_bytes())["native"]
    assert len(rows)==len(native)==601
    for row,expected in zip(rows,sorted(native,key=lambda r:r["name"]),strict=True):
        assert row["name"]==expected["name"]
        assert row["kernel"]==dict(dependencies=expected["checked"])
        assert row["constants"]==expected["constants"]
        assert row["claim"].replace("Eo.","")==expected["claim"]
    return rows


def upstream(repo):
    inv = inventory(repo)
    rows = []
    verification = repo/"verification"
    upstream = model.capture(["lake","env","printenv","LEAN_PATH"],verification).strip()
    paths = [(verification/entry).resolve() for entry in upstream.split(os.pathsep)]
    with TemporaryDirectory() as scratch:
        temp = Path(scratch)
        model.combine_libraries(repo,temp)
        for start in range(0,len(inv["built_origins"]),8):
            modules = inv["built_origins"][start:start+8]
            group = batch(temp,[temp,*paths],modules)
            for module in modules:
                names = {r["name"] for r in group if r["module"]==module}
                expected = {n for n in EXPECTED if n.startswith("_private."+module+".0.")}
                assert expected and expected <= names
            rows.extend(group)
    seen = {r["name"] for r in rows}
    assert len(rows)==len(seen)
    unresolved = [r["name"] for r in rows if "error" in r["kernel"] or
                  not set(r["kernel"]["dependencies"]) <= STANDARD]
    return dict(inventory=inv, inspected=rows, missing=sorted(EXPECTED-seen),
                additional=sorted(seen-EXPECTED), unresolved=unresolved)


if __name__=="__main__":
    assert __debug__
    repo = Path(sys.argv[1]).resolve()
    if len(sys.argv)==4 and sys.argv[2]=="--projection":
        print(json.dumps(projected(repo,Path(sys.argv[3]).resolve()),sort_keys=True,indent=2))
    else:
        assert len(sys.argv)==2
        result = upstream(repo)
        print(json.dumps(result,sort_keys=True,indent=2))
        if result["missing"] or result["unresolved"]:
            sys.exit(1)
