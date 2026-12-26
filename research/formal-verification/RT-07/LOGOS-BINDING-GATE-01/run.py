"""Build the pinned runtime binding in import order, then inspect its environment."""
from graphlib import TopologicalSorter
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BINDING = ROOT / "research/PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding"
BENCH = HERE.parents[1] / "PROOF-OBLIGATION-BENCHMARK"
CPC, LEAN = [Path(os.environ[k]).resolve() for k in ("CPC", "LEAN")]
WORK = Path(sys.argv[1]).resolve()
LIB = CPC / ".lake/build/lib/lean"
BASE = "fc466d203ee400e5f3d482fa11819860e5d53777"
LOGOS = "cf18742973861b3718d04c5f25775448098ff474"
ALLOWED = {"propext", "Quot.sound", "Classical.choice"}


def digest(p):
    return sha256(p.read_bytes()).hexdigest()


def invoke(*args):
    cmd = [LEAN, "-j1", "-DwarningAsError=true", *args]
    result = subprocess.run(cmd, cwd=WORK, env=dict(os.environ, LEAN_PATH=f"{WORK}:{LIB}", LEAN_NUM_THREADS="1"),
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=300)
    return dict(args=list(map(str, args)), exit=result.returncode, output=result.stdout)


def save(data):
    (WORK / "receipt.json").write_text(json.dumps(data, indent=2, sort_keys=True))


def build():
    WORK.mkdir()
    assert subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=CPC, text=True).strip() == LOGOS
    assert not subprocess.check_output(["git", "status", "--short", "-uno"], cwd=CPC)
    subprocess.run(["git", "diff", "--exit-code", BASE, "--", BINDING, BENCH / "symbolic-cpc-results",
                    BENCH / "symbolic-smt-results"], cwd=ROOT, check=True)
    sources = {p.stem:p for p in sorted(BINDING.glob("*.lean")) if p.name != "lakefile.lean"}
    graph = {name: sorted(set(re.findall(r"^import (\w+)$", p.read_text(), re.M)) & sources.keys())
             for name, p in sources.items()}
    version = subprocess.check_output([LEAN, "--version"], text=True).strip()
    assert "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9" in version
    data = dict(base=BASE, logos=LOGOS, lean=version, lean_sha256=digest(LEAN),
                runtime={str(p.relative_to(LIB)):digest(p) for p in sorted(LIB.rglob("*.olean*"))
                         if p.suffix in (".olean", ".private", ".server")}, modules=[], tests={})
    for name in TopologicalSorter(graph).static_order():
        p = sources[name]
        shutil.copyfile(p, WORK / p.name)
        result = invoke("-o", name+".olean", p.name)
        data["modules"].append(dict(name=name, sha256=digest(p), imports=graph[name], build=result))
        save(data)
        assert result["exit"] == 0, result
    for name, p in sources.items():
        if re.search("^def main\\b", p.read_text(), re.M):
            args = []
            if name == "SymbolicCpcCertificate":
                for f in [BENCH/"symbolic-smt-results/absolute.smt2", BENCH/"symbolic-cpc-results/absolute-cvc5.txt"]:
                    shutil.copyfile(f, WORK / f.name)
                    args.append(f.name)
                data["inputs"] = {arg:digest(WORK / arg) for arg in args}
            result = invoke("--run", p.name, *args)
            data["tests"][name] = result
            save(data)
            assert result["exit"] == 0, result


if __name__ == "__main__" and len(sys.argv) == 2:
    build()


def inspect(names):
    source = (HERE / "dependencies.lean.in").read_text().replace("IMPORTS", "\n".join("import "+n for n in names))
    (WORK / "Inspect.lean").write_text(source.replace("MODULES", json.dumps(names)))
    result = invoke("Inspect.lean")
    assert not result["exit"], result["output"][:800]
    return sorted(json.loads(result["output"]), key=lambda x: (x["module"], x["name"]))


def eligible(rows):
    return all(r["kind"] == "theorem" and set(r["axioms"]) <= ALLOWED for r in rows)


def audit():
    data = json.loads((WORK / "receipt.json").read_bytes())
    assert len(data["tests"]) == 7
    names = [r["name"] for r in data["modules"] if r["name"] not in data["tests"]]
    rows = inspect(names)
    for name in data["tests"]:
        rows += inspect([name])
    data["declarations"] = rows
    data["eligible"] = eligible(rows)
    data["controls"] = {}
    save(data)
    for label, body in {
        "Local": "axiom localAssumption : False\ntheorem usesLocal : False := localAssumption",
        "Sorry": "theorem placeholder : False := by sorry",
        "Admitted": "theorem admitted : False := by admit",
        "Native": "theorem computed : (List.range 20).length = 20 := by native_decide"
    }.items():
        path = WORK / (label+".lean")
        path.write_text("import Lean\n" + body + "\n")
        build_result = invoke("-o", label+".olean", path.name)
        declarations = [] if build_result["exit"] else inspect([label])
        accepted = not build_result["exit"] and eligible(declarations)
        data["controls"][label] = dict(source=path.read_text(), build=build_result,
                                       declarations=declarations, eligible=accepted)
        save(data)
        assert not accepted
    assert data["eligible"]


if __name__ == "__main__" and sys.argv[2:] == ["audit"]:
    audit()
