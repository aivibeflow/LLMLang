"""Compile disposable overlay from pinned tracked sources. Argument is a fresh directory."""
import hashlib, subprocess, sys
from pathlib import Path
here = Path(__file__).resolve().parent
out = Path(sys.argv[1]).resolve()
out.mkdir()
archive = subprocess.check_output(["git","archive","17ac035a809a40acd5ff17b7b97290075aaaa34e","draft"], cwd=here.parents[3])
subprocess.run(["tar","xf","-"], input=archive,cwd=out,check=True)
source = out/"draft/src/server/lib.rs"
assert hashlib.sha256(source.read_bytes()).hexdigest()=="88cd35e8faf4f3391ad061844fd47fec289bded08bdd0cc25f5c8d04db72dead"
anchor = "        let failures = if portable.is_none() {"
original = source.read_text()
assert original.count(anchor)==1
source.write_text(original.replace(anchor,(here/"hook.rs").read_text()+anchor))
subprocess.run(["cargo","build","--locked","--offline","--bin","llmlang-server"],cwd=out/"draft/build/server",check=True)
