"""Build just the semantic probe's dependency closure against the verified 4.34 runtime."""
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
BINDING = HERE.parents[2] / "PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding"
PIN = "cf18742973861b3718d04c5f25775448098ff474"


def sha(path):
    return sha256(path.read_bytes()).hexdigest()


def run(logo, work):
    lib = logo / ".lake/build/lib/lean"
    assert subprocess.check_output(["git","rev-parse","HEAD"], cwd=logo, text=True).strip() == PIN
    assert not subprocess.check_output(["git", "status", "--short", "-uno"], cwd=logo)
    lean = Path(shutil.which("lean")).resolve()
    version = subprocess.check_output([lean, "--version"], text=True).strip()
    assert "293d5d0c0c3f3dded4688b3ccd6a33939ac5102b" in version
    env = dict(os.environ, LEAN_PATH=f"{work}:{lib}", LEAN_NUM_THREADS="1")
    work.mkdir(exist_ok=True)
    receipt = dict(logos=PIN, lean=version, lean_sha256=sha(lean), steps=[],
                   runtime={str(f.relative_to(lib)):sha(f) for f in sorted(lib.rglob("*.olean*"))
                            if f.suffix in (".olean", ".private", ".server")})

    def invoke(*args):
        result = subprocess.run([lean,"-j1","-DwarningAsError=true",*args], cwd=work,
                                env=env, text=True, capture_output=True, timeout=300)
        receipt["steps"].append(dict(args=args, exit=result.returncode, stdout=result.stdout, stderr=result.stderr,
                                    source=sha(work / next(a for a in args if a.endswith(".lean")))))
        (work/"trace.json").write_text(json.dumps(receipt, indent=2))
        assert not result.returncode, result.stdout[-1000:]+result.stderr[-500:]
        return result.stdout

    files = {p.stem:p for p in BINDING.glob("*.lean")}
    todo = ["SourceWireRefutationTests"]
    deps = {}
    while todo:
        name = todo.pop()
        if name in deps:
            continue
        deps[name] = sorted(set(re.findall(r"^import (\w+)$", files[name].read_text(), re.M)) & files.keys())
        todo.extend(deps[name])
    for name in TopologicalSorter(deps).static_order():
        source = files[name]
        shutil.copyfile(source, work / source.name)
        invoke("-o", name+".olean", source.name)
    for name in ("Kernel.lean","Probe.lean"):
        shutil.copyfile(HERE/name, work/name)
    invoke("Kernel.lean")
    invoke("--run","SourceWireRefutationTests.lean")
    wire = invoke("--run","Probe.lean").splitlines()[0]
    from mutations import mutations
    variants = mutations(wire)
    (work/"cases.jsonl").write_text("".join(w+"\n" for w in variants.values()))
    receipt["variants"] = variants
    invoke("--run", "Probe.lean", "cases.jsonl")


if __name__ == "__main__":
    run(*(Path(arg).resolve() for arg in sys.argv[1:]))
