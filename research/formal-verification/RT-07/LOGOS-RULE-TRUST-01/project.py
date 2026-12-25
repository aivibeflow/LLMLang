"""Project unchanged upstream proofs, then change just three decision tactics."""
from pathlib import Path
from hashlib import sha256
import json
import os
import subprocess
import sys

here = Path(__file__).resolve().parent
repo, out = map(lambda p: Path(p).resolve(), sys.argv[1:])
proofs = repo/"Cpc/Proofs"
rule = "Rules/Bool_not_ite_elim.lean"
rel = Path("Cpc/Proofs")/rule

def lines(path,start,end):
    return "".join((proofs/path).read_text().splitlines(True)[start-1:end])

inv = "RuleSupport/TypeInversionSupport.lean"
aliases = "".join(s for s in (proofs/"TermCompat.lean").read_text().splitlines(True)
                  if s.startswith(("abbrev eq ","abbrev not ","abbrev ite ")))
prefix = """module
public import Cpc.Logos
import all Cpc.Logos
public import Lean
open Eo SmtEval
set_option linter.unusedVariables false
set_option maxHeartbeats 10000000
namespace Term
""" + aliases + """end Term
namespace RuleProofs
""" + lines("RuleSupport/Support.lean",139,173) + lines(inv,21,31) + lines(inv,208,255) + "end RuleProofs\n"
original = prefix + lines(rule,12,119) + (here/"Family.lean.in").read_text()
assert original.count("native_decide")==3
env = dict(os.environ, LEAN_PATH=str(repo/".lake/build/lib/lean"),LEAN_NUM_THREADS="1")
for variant,source in [("native",original),("kernel",original.replace("native_decide","decide +kernel"))]:
    root = out/variant
    (root/rel).parent.mkdir(parents=True,exist_ok=True)
    (root/rel).write_text(source)
    cmd = ["lean","-j1","-DwarningAsError=true","-o",str(rel.with_suffix(".olean")),str(rel)]
    with (root/"log").open("w") as log:
        result = subprocess.run(["timeout","-k","10","600",*cmd],cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT)
    print(variant, result.returncode,flush=True)
    if result.returncode:
        sys.exit(1)
    data = json.loads((root/"log").read_text())
    data["sha256"] = sha256(source.encode()).hexdigest()
    (out/(variant+".json")).write_text(json.dumps(data,sort_keys=True,indent=2))
