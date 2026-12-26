#!/usr/bin/env python3
"""Compile two real host-language fixtures and capture exact observations."""
import argparse, hashlib, itertools, json, pathlib, subprocess, tempfile
p=argparse.ArgumentParser()
p.add_argument("--path",type=pathlib.Path,default=pathlib.Path(__file__).resolve().parent)
p.add_argument("--rustc",type=pathlib.Path,required=True)
p.add_argument("--cc",type=pathlib.Path,default=pathlib.Path("/usr/bin/gcc"))
a=p.parse_args()
root=a.path.resolve()
policy=json.loads((root/"protocol.json").read_text())
def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()
rust,cc=(x.resolve(strict=True) for x in (a.rustc,a.cc))
receipt={"sources":{name:sha(root/name) for name in ("constructor.rs","constructor.c","protocol.json")},
 "tools":{name:{"sha256":sha(exe),"version":subprocess.check_output([exe,"--version"],text=True)} for name,exe in (("rustc",rust),("cc",cc))},
 "artifacts":[],"rows":[]}
axes=policy["axes"]
with tempfile.TemporaryDirectory(prefix="construct-observation-") as out:
 out=pathlib.Path(out)
 fixture=out/"fixture"
 fixture.write_bytes(bytes((42,)))
 before=sha(fixture)
 for impl,opt in itertools.product(axes["implementations"],axes["opt_levels"]):
  exe=out/(impl+opt)
  name="constructor.rs" if impl=="rust" else "constructor.c"
  flags=["--edition=2021","-C","opt-level="+opt] if impl=="rust" else ["-std=c17","-O"+opt,"-Wall","-Wextra","-Werror"]
  tool=rust if impl=="rust" else cc
  subprocess.run([tool,*flags,root/name,"-o",exe],check=True,capture_output=True,timeout=30)
  receipt["artifacts"].append({"implementation":impl,"opt":opt,"sha256":sha(exe),"flags":flags})
  for option,domain,case in itertools.product(axes["policies"],axes["domains"],axes["cases"]):
   q=subprocess.run([exe,fixture,option,domain,case,str(policy["values"][case])],capture_output=True,text=True,timeout=4)
   receipt["rows"].append({"implementation":impl,"opt":opt,"policy":option,"domain":domain,"case":case,
                          "exit":q.returncode,"stdout":q.stdout,"stderr":q.stderr,"fixture_unchanged":sha(fixture)==before})
print(json.dumps(receipt,indent=2))
