"""Independently derive the roster from pinned source and inspect both ledgers."""
from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BINDING = ROOT / "research/PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding"
CPC = Path(os.environ["CPC"]).resolve()
LEAN = Path(os.environ["LEAN"]).resolve()
STANDARD = {"Classical.choice", "propext", "Quot.sound"}
BASE = "fc466d203ee400e5f3d482fa11819860e5d53777"
LOGOS = "cf18742973861b3718d04c5f25775448098ff474"


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def verify(data):
    assert data["base"] == BASE and data["logos"] == LOGOS
    assert data["lean_sha256"] == digest(LEAN)
    assert data["lean"] == subprocess.check_output([LEAN, "--version"], text=True).strip()
    assert "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9" in data["lean"]
    lib = CPC / ".lake/build/lib/lean"
    assert "Cpc/Api.olean" in data["runtime"]
    assert data["runtime"] == {str(f.relative_to(lib)):digest(f) for f in lib.rglob("*.olean*")
                               if f.suffix in (".olean", ".private", ".server")}
    files = {p.stem:p for p in BINDING.glob("*.lean") if p.name != "lakefile.lean"}
    seen, mains, named = set(), set(), []
    for mod in data["modules"]:
        name = mod["name"]
        assert name not in seen and name in files
        path = files[name]
        assert digest(path) == mod["sha256"]
        assert mod["build"]["exit"] == 0 and mod["build"]["args"] == ["-o", name+".olean", path.name]
        imports = set()
        for line in path.read_text().splitlines():
            if line.startswith("import ") and line.split()[1] in files:
                imports.add(line.split()[1])
            if line.startswith("def main "):
                mains.add(name)
            match = re.match(r"^(?:private )?theorem (\S+)", line)
            if match:
                named.append((name, match[1]))
        assert imports <= seen and sorted(imports) == mod["imports"]
        seen.add(name)
    assert seen == files.keys() and mains == data["tests"].keys()
    for name, run in data["tests"].items():
        assert run["exit"] == 0 and run["args"][:2] == ["--run", name+".lean"] and run["output"].strip()
    bench = HERE.parents[1] / "PROOF-OBLIGATION-BENCHMARK"
    assert data["inputs"] == {p.name:digest(p) for p in (bench / "symbolic-smt-results/absolute.smt2",
                                                        bench / "symbolic-cpc-results/absolute-cvc5.txt")}
    assert data["tests"]["SymbolicCpcCertificate"]["output"].strip() == "source-bound Logos verdict: correct"
    rows = data["declarations"]
    assert len({(r["module"], r["name"]) for r in rows}) == len(rows)
    for mod, suffix in named:
        assert any(row["module"] == mod and row["name"].endswith("."+suffix) for row in rows), (mod, suffix)
    assert all(row["kind"] == "theorem" and row["module"] in files and set(row["axioms"]) <= STANDARD for row in rows)
    assert data["eligible"] is True
    controls = data["controls"]
    assert set(controls) == {"Native", "Local", "Sorry", "Admitted"}
    for name, info in controls.items():
        assert not info["eligible"]
        if name in ("Sorry", "Admitted"):
            assert info["build"]["exit"] != 0 and "uses `sorry`" in info["build"]["output"]
        else:
            assert info["build"]["exit"] == 0
            axiom, = [r["name"] for r in info["declarations"] if r["kind"] == "axiom"]
            assert axiom not in STANDARD and any(r["kind"] == "theorem" and axiom in r["axioms"] for r in info["declarations"])
    return dict(modules=len(files), entry_points=sorted(mains), named_source_theorems=len(named),
                theorem_declarations=len(rows), modules_with_theorems=len({r["module"] for r in rows}),
                no_axioms=sum(not r["axioms"] for r in rows), dependencies=Counter(a for r in rows for a in r["axioms"]))


def upstream():
    assert subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=CPC, text=True).strip() == LOGOS
    archive = HERE.parent / "LOGOS-NATIVE-AXIOM-ORIGINS-01/origins.json.gz"
    old = json.loads(gzip.decompress(archive.read_bytes()))
    native = {n:r for n,r in old["declarations"].items() if n not in STANDARD}
    counts = Counter(r["module"] for r in native.values())
    assert counts == {m:r["native_axioms"] for m,r in old["module_inputs"].items()}
    for record in [old["compiled_api"], *old["module_inputs"].values()]:
        source = record["module_source"]
        assert digest(CPC/source) == record["module_source_sha256"]
        assert all("native_decide" in n and n.startswith("_private."+module+".")
                   for module in [source[:-5].replace("/", ".")] for n,r in native.items() if r["module"] == module)
    assert all(("theorem "+root) in (CPC/"Cpc/ApiCorrect.lean").read_text() for root in old["roots"])
    return dict(archive_sha256=digest(archive), roots=old["roots"], native_axioms=len(native),
                modules=len(counts), eligible=set(old["declarations"]) <= STANDARD)


if __name__ == "__main__":
    assert __debug__
    first, second = [json.loads(gzip.decompress(Path(p).read_bytes())) for p in sys.argv[1:]]
    assert first == second
    summary = verify(first)
    for mutation in [lambda x: x["modules"].pop(), lambda x: x["tests"]["Main"].update(exit=1),
                     lambda x: x["declarations"][0]["axioms"].append("foreign"),
                     lambda x: x.update(logos="stale"), lambda x: x["controls"]["Native"].update(eligible=True)]:
        changed = deepcopy(first)
        mutation(changed)
        try:
            verify(changed)
        except AssertionError:
            continue
        raise ValueError("accepted altered evidence")
    print(json.dumps(dict(binding=summary, archived=upstream()), indent=2, sort_keys=True))
