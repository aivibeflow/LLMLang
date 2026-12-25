"""Supply an explicit proof at exactly the imported tuple axiom's type, without rewriting Logos."""
from pathlib import Path
import os
import json
import subprocess
import sys
from tempfile import TemporaryDirectory
from audit import HERE, PRIOR, STANDARD, sha
from imported import model
from inventory import inventory

assert __debug__
repo=Path(sys.argv[1]).resolve()
inv=inventory(repo)
module="Cpc.Proofs.Translation.Datatypes"
assert module in inv["built_origins"]
name,=[n for n in json.loads(PRIOR.read_bytes())["verdict_native_axioms"]
       if ".smtx_typeof_tuple_unit_translation." in n]
claim="\n".join((repo/"Cpc/Proofs/Translation/Datatypes.lean").read_text().splitlines()[134:141])
assert claim.endswith(" := by")
proof=(HERE/"Tuple.lean.in").read_text().replace("CLAIM",claim.removesuffix(" := by"))
source="""import Lean
import Cpc.Proofs.Translation.Datatypes
""" + proof + """
open Lean Elab Command
run_cmd do
  let env ← getEnv
  for (n, ci) in env.constants do
    if n.toString != "TARGET" then continue
    let .axiomInfo ax := ci | throwError "wrong kind"
    let value := mkConst ``tupleReduction
    let .ok inferred := Kernel.check env {} value | throwError "invalid term"
    unless (Kernel.isDefEq env {} inferred ax.type).toOption == some true do
      throwError "wrong type"
    let falseEq := mkApp3 (mkConst ``Eq [1]) (mkConst ``Bool) ax.type.getAppArgs[1]! (mkConst ``Bool.false)
    unless (Kernel.isDefEq env {} inferred falseEq).toOption == some false do
      throwError "altered type was not refused"
    liftCoreM <| addDecl (.thmDecl { name := `tupleChecked, type := ax.type, value := value, levelParams := [] })
    let deps ← Lean.collectAxioms `tupleChecked
    logInfo (Json.mkObj [("name",toJson n.toString),("checked",toJson (deps.toList.map Name.toString))]).compress
    return
  throwError "missing native axiom"
""".replace("TARGET",name)
with TemporaryDirectory() as scratch:
    work=Path(scratch)
    verification=repo/"verification"
    model.combine_libraries(repo,work)
    paths=model.capture(["lake","env","printenv","LEAN_PATH"],verification).strip()
    file=work/"Tuple.lean"
    file.write_text(source)
    proc=subprocess.run(["lean","-j1","-DwarningAsError=true",str(file)],cwd=verification,
                         env=dict(os.environ,LEAN_PATH=f"{work}:{paths}",LEAN_NUM_THREADS="1"),
                         timeout=300,text=True,capture_output=True)
    assert proc.returncode==0 and not proc.stderr,proc
    row=json.loads(proc.stdout.splitlines()[-1])
    assert row["name"]==name and set(row["checked"])<=STANDARD
    print(json.dumps(dict(source=sha(source.encode()),module=inv["objects"][module],
                          private=inv["private"][module],stdout=proc.stdout),indent=2))
