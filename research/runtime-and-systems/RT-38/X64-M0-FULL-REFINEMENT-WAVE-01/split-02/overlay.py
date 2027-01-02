"""Extend the registered first overlay without changing upstream files."""
from pathlib import Path
import subprocess
import sys

source, output = map(Path, sys.argv[1:])
first = Path(__file__).resolve().parent.parent / "split-01"
subprocess.run([sys.executable, first / "make-overlay.py", source, output], check=True)
root = output / "proof/ROOT"
text = root.read_text()
parent = "RT38_PC99_Cut"
for suffix, theory in [
    ("Schedule", "AInvs.ArchDetSchedSchedule_AI"),
    ("Levity", "Refine.LevityCatch"),
    ("Design", "Refine.ArchRefine"),
]:
    name = "RT38_PC99_" + suffix
    (root.parent / suffix).mkdir()
    text += f"""
session {name} in "{suffix}" = {parent} +
  sessions {theory.split('.')[0]}
  theories "{theory}"
"""
    parent = name
root.write_text(text.replace("= RT38_PC99_Cut +", f"= {parent} +", 1))
