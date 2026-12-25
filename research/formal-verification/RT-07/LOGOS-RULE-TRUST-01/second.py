"""Probe the actual 167-way split and expose the final missing type-preservation premise."""
import json
import os
from pathlib import Path
import subprocess
import sys
from audit import HERE, sha

assert __debug__
repo, out = (Path(p).resolve() for p in sys.argv[1:])
proofs = repo/"Cpc/Proofs"
module = "Cpc.Proofs.Closed.IsClosedRec"
rel = Path(*module.split(".")).with_suffix(".lean")
target = "smtx_typeof_uop_eo_list_cons_apply_eq_none"

def select(path,start,end):
    return "".join((proofs/(path+".lean")).read_text().splitlines(True)[start-1:end])

full = "TypePreservation/Full"
body = select("Closed/IsClosedRec",23,174)
header = """module
public import Lean
public import Cpc.SmtTranslate
import all Cpc.SmtTranslate
public import Cpc.Logos
import all Cpc.Logos
public section
""" + select("Closed/IsClosedRec",15,22) + """
namespace TranslationProofs
""" + select("Translation/Apply",1277,1279) + """  rfl
end TranslationProofs
namespace Smtm
""" + select("TypePreservation/Common",340,341) + select(full,2820,2831) + select(full,2932,2936) + """
end Smtm
"""
binder = "    (term_type_has_no_none_components_of_non_none :\n"+select(full,4157,4157).removesuffix(" := by\n")+")\n"
tail = (HERE/"Family.lean.in").read_text().replace("typeof_args_of_prog_bool_not_ite_elim_bool",target)
conditional = body.replace("theorem "+target+"\n","theorem "+target+"\n"+binder)
lib = repo/".lake/build/lib/lean"
def run(root,source):
    file = root/rel
    file.parent.mkdir(exist_ok=True,parents=True)
    file.write_text(source)
    proc = subprocess.run(["timeout","-k","10","300","lean","-j1","-DwarningAsError=true",
                           "-o",str(rel.with_suffix(".olean")),str(rel)],env=dict(os.environ,LEAN_PATH=str(lib),
                           LEAN_NUM_THREADS="1"),cwd=root,text=True,capture_output=True)
    (root/"log").write_text(proc.stdout+proc.stderr)
    print(root.name,proc.returncode,flush=True)
    return proc

results = {}
for name,text in [("full",body),("native",conditional),("kernel",conditional.replace("native_decide","decide +kernel"))]:
    source = header+text+("" if name=="full" else tail)
    proc = run(out/name,source)
    if name=="full":
        assert proc.returncode==1 and "Unknown identifier `term_type_has_no_none_components_of_non_none`" in proc.stdout
        assert proc.stdout.count("error")==1
        results[name]=dict(source=sha(source.encode()),exit=proc.returncode,log=proc.stdout+proc.stderr)
    else:
        assert proc.returncode==0,proc.stdout[-500:]
        results[name]=dict(source=sha(source.encode()),report=json.loads(proc.stdout))
    (out/"results.json").write_text(json.dumps(results,indent=2,sort_keys=True))
