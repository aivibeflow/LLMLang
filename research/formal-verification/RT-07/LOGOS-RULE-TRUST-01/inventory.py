"""Inspect pinned upstream inputs, literal import paths and available compiled objects."""
from functools import cache
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

from families import ARCHIVE, LOGOS

def digest(path):
    return sha256(path.read_bytes()).hexdigest()

def revision(repo):
    assert not subprocess.check_output(["git","status","--porcelain","-uno"],cwd=repo)
    return subprocess.check_output(["git","rev-parse","HEAD"],cwd=repo,text=True).strip()

def inventory(repo):
    assert revision(repo)==LOGOS
    assert "293d5d0c0c3f3dded4688b3ccd6a33939ac5102b" in subprocess.check_output(["lean","--version"],text=True)
    verification = repo/"verification"
    src = Path(subprocess.check_output(["lean","--print-prefix"],text=True).strip())/"src/lean/Lean"
    lean = {path:digest(src/path) for path in ("Elab/Tactic/Decide.lean","Meta/Native.lean")}
    manifest = verification/"lake-manifest.json"
    pinned = {}
    objects = {}
    for entry in json.loads(manifest.read_bytes())["packages"]:
        if entry["type"] != "git":
            continue
        name = entry["name"]
        root = verification/".lake/packages"/name
        pinned[name] = revision(root)
        assert pinned[name]==entry["rev"]
        objects[name] = len(list((root/".lake/build/lib/lean").rglob("*.olean")))
    assert pinned["mathlib"]=="5ed2965256430c3649e86755f9576b54eca72435"
    archive = json.loads(gzip.decompress(ARCHIVE.read_bytes()))
    origins = set(archive["module_inputs"])
    @cache
    def imports(name):
        path = repo/(name.replace(".","/")+".lean")
        if not path.exists():
            return []
        return sorted(set(re.findall(r"(?m)^(?:public )?(?:meta )?import (?:all )?([\w.]+)",path.read_text())))
    def walk(name):
        seen = set()
        todo = [name]
        while todo:
            n = todo.pop()
            if n not in seen:
                seen.add(n)
                todo.extend(imports(n))
        return seen
    api = walk("Cpc.ApiCorrect")
    assert origins <= api and len(origins) == 194
    for n in origins:
        path = repo/(n.replace(".","/")+".lean")
        assert digest(path)==archive["module_inputs"][n]["module_source_sha256"]
    common = set.intersection(*(walk(m) for m in origins))
    assert "Cpc.SmtReal" in common
    rules = {"Cpc.Proofs.Rules."+p.stem for p in (repo/"Cpc/Proofs/Rules").glob("*.lean")}
    compiled = {}
    for package in [verification,repo]:
        lib = package/".lake/build/lib/lean"
        for obj in sorted(lib.rglob("*.olean")):
            compiled[".".join(obj.relative_to(lib).with_suffix("").parts)] = digest(obj)
    private = {}
    for module in sorted(origins.intersection(compiled)):
        path = (verification/".lake/build/lib/lean"/module.replace(".","/")).with_suffix(".olean.private")
        private[module] = digest(path)
    return dict(logos=LOGOS, lean_sources=lean, manifest=digest(manifest), pins=pinned, private=private,
                package_objects=objects, objects=compiled, rules=len(rules),
                built_rules=sorted(rules.intersection(compiled)), built_origins=sorted(origins.intersection(compiled)),
                api_origins=len(origins), api_imports=sorted(api), shared_imports=sorted(common))

if __name__=="__main__":
    assert __debug__
    print(json.dumps(inventory(Path(sys.argv[1]).resolve()),indent=2,sort_keys=True))
