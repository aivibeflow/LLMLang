"""Insert parents only after the last current heap, retaining exact prefix paths."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

here = Path(__file__).resolve().parent
cuts = json.loads((here / "cuts.json").read_text())
heaps = Path(os.environ["USER_HOME"]) / ".isabelle/heaps/polyml-5.9.2_x86_64_32-linux"
prefix = json.loads((here.parent / "build.json").read_text())["sessions"]
for session, receipt in prefix.items():
    if session == "RT38_PC99_Design":
        continue
    for path, field in [(heaps / session, "heap_sha256"),
                        (heaps / "log" / (session + ".db"), "database_sha256")]:
        with path.open("rb") as f:
            digest = hashlib.file_digest(f, "sha256").hexdigest()
        if digest != receipt[field]:
            raise ValueError(path)
        print(session, field, digest, flush=True)
root = Path("overlay/proof/ROOT")
with tempfile.TemporaryDirectory() as scratch:
    subprocess.run(["python3", here.parent / "overlay.py", "l4v", scratch], check=True)
    for file in ["ROOTS", "proof/ROOT"]:
        if (Path(scratch) / file).read_bytes() != (Path("overlay") / file).read_bytes():
            raise ValueError(file)
archive = Path("prior")
archive.mkdir()
for path in ["build.json", "build.log", "memory.csv", "termination.json", "dry.log", "graph.tsv",
             "checks.log", "pins.log", "post.log", "post.exit"]:
    Path(path).rename(archive / path)
for path in (heaps / "log").glob("RT38_PC99_Design.*"):
    shutil.copy2(path, archive)
shutil.copy2(root, archive)
parent = "RT38_PC99_Levity"
entries = []
for suffix, theories in cuts.items():
    name = "RT38_PC99_" + suffix
    (root.parent / suffix).mkdir()
    body = " ".join('"' + t + '"' for t in theories)
    entries.append(f'session {name} in "{suffix}" = {parent} +\n  sessions Refine\n  theories {body}\n\n')
    parent = name
old = 'session RT38_PC99_Design in "Design" = RT38_PC99_Levity +'
text = root.read_text()
if text.count(old) != 1:
    raise ValueError(old)
root.write_text(text.replace(old, "".join(entries) + old.replace("RT38_PC99_Levity", parent)))
