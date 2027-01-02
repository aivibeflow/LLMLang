"""Clean Lean reconstruction from restricted syntax, independent of gate verdicts."""

from pathlib import Path
import json, os, subprocess, sys, tempfile, time
from inputs import SIG, NEW, WRONG

HERE = Path(__file__).resolve().parent
I = HERE.parent / "CHECKED-INCREMENT-01"
sys.path.insert(0, str(I))
import gate
from importlib.util import spec_from_file_location, module_from_spec

spec = spec_from_file_location("earlier", I / "audit.py")
earlier = module_from_spec(spec)
spec.loader.exec_module(earlier)


def proof(body):
    return earlier.rebuild(dict(body=body, signature=SIG))


def replay(work):
    report = gate.prepare(work)
    full = proof(NEW)
    tests = {
        "Complete": full,
        "OnlySuccess": full.split("theorem overflow")[0] + "#print axioms success\n",
        "Wrong": proof(WRONG),
        "Zero": f"""import Closure
open NativeVCGPaths
theorem counterexample :
    (NativeVIRDecoder.decode "{SIG}" "{WRONG}").map
      (fun b => NativeVIRDecoder.meaning b ⟨0, 0⟩) =
      some ⟨.returned 2, 2⟩ ∧ (2 : Int) ≠ 0 + 1 := by exact ⟨rfl, by decide⟩
#print axioms counterexample
""",
    }
    for label, src in tests.items():
        f = work / (label + ".lean")
        f.write_text(src)
        start = time.monotonic_ns()
        res = subprocess.run(
            [gate.lean, "-DwarningAsError=true", f.name],
            env={"LEAN_PATH": str(work)},
            cwd=work,
            capture_output=True,
            text=True,
            timeout=55,
        )
        report[label] = dict(
            source=src,
            sha=gate.sha(f),
            stdout=res.stdout,
            stderr=res.stderr,
            exit=res.returncode,
            cost=gate.meter(start),
        )
        if label == "Wrong":
            assert res.returncode == 1 and "unsolved goals" in res.stdout
        else:
            assert res.returncode == 0 and not res.stderr and "sorryAx" not in res.stdout, (label, res.stdout)
    return report


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    with tempfile.TemporaryDirectory() as temp:
        print(json.dumps(replay(Path(temp) / "lean"), sort_keys=True, indent=2))
