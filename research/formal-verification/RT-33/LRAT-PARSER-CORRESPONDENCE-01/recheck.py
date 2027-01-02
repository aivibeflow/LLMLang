"""Supplemental per-module Lean kernel replay on the archived source hashes."""
import gzip
from hashlib import sha256
import json
from pathlib import Path
import os
import subprocess
import sys
from tempfile import TemporaryDirectory

here = Path(__file__).resolve().parent
receipt = json.load(gzip.open(here / "raw.json.gz"))
lean = Path(sys.argv[1]).resolve(strict=True)
if sha256(lean.read_bytes()).hexdigest() != receipt["pins"]["lean"]:
    sys.exit("Lean binary differs from the recorded build")
with TemporaryDirectory() as tmp:
    env = os.environ | {"LEAN_PATH": tmp, "PATH": str(lean.parent) + os.pathsep + os.environ["PATH"]}
    for name in "Ordered Trace Strict Wire Dimacs Guards Bridge Main".split():
        facts = receipt["modules"][name]
        src = Path(tmp) / (name + ".lean")
        src.write_bytes((here.parents[3] / facts["path"]).read_bytes())
        if sha256(src.read_bytes()).hexdigest() != facts["sha256"]:
            sys.exit(name + " source differs")
        build = subprocess.run(
            [lean, "-DwarningAsError=true", "-o", name + ".olean", "-c", name + ".c", src.name],
            cwd=tmp, env=env, check=True, capture_output=True, timeout=180
        )
        if build.stdout.decode() != facts["log"] or build.stderr:
            sys.exit(name + " axiom log differs")
        if sha256((Path(tmp) / (name + ".c")).read_bytes()).hexdigest() != facts["c"]:
            sys.exit(name + " generated C differs")
        subprocess.run([lean.with_name("leanchecker"), "-v", name], cwd=tmp, env=env, timeout=90, check=True)
        print(name, "source, log, C and replay passed", flush=True)
