"""Read back actual CParser heap contents, including the missing progress marker."""
import hashlib
import json
import os
from pathlib import Path
import re
import sqlite3
import subprocess

home = Path(os.environ["USER_HOME"]) / ".isabelle/heaps/polyml-5.9.2_x86_64_32-linux"
log = Path("parser.log").read_text()
started = re.findall(r"^CParser: theory (\S+)$", log, re.M)
finished = re.findall(r"^CParser: theory (\S+) 100% ", log, re.M)
if len(set(started)) != 35 or len(started) != 35 or len(set(finished)) != len(finished):
    raise ValueError("unexpected theory trace")
if not set(finished) <= set(started) or not re.search(r"^Finished CParser \(", log, re.M):
    raise ValueError("unexpected session trace")
if "***" in log:
    raise ValueError("diagnostic in CParser build")

db = home / "log/CParser.db"
with sqlite3.connect(db.as_uri() + "?mode=ro&immutable=1", uri=True) as conn:
    row, = conn.execute("select return_code, output_heap from isabelle_session_info where session_name='CParser'")
    if row[0] != 0 or not row[1] or conn.execute("pragma quick_check").fetchall() != [("ok",)]:
        raise ValueError("CParser database")
    for kind in ["PIDE/document_id", "PIDE/markup", "theory/parents"]:
        names = [r[0] for r in conn.execute("select theory_name from isabelle_exports where name=?", (kind,))]
        if sorted(names) != sorted(started):
            raise ValueError(kind)
    target, = conn.execute("select name from isabelle_sources where name like '%/TargetNumbers.ML'")
    if target[0] != "$RT38_PARSER_INPUT_DIR/TargetNumbers.ML":
        raise ValueError(target)
expr = 'List.app (fn n => writeln ("LOADED " ^ Context.theory_long_name (Thy_Info.get_theory n))) (Thy_Info.get_names ())'
result = subprocess.check_output(["isabelle/bin/isabelle", "ML_process", "-d", str(Path("l4v").resolve()),
                                  "-l", "CParser", "-e", expr], text=True)
names = re.findall("^LOADED (\\S+)$", result, re.M)
if sorted(n for n in names if n in started) != sorted(started):
    raise ValueError("theory absent or duplicated in CParser heap")
hashes = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in (home / "CParser", db, Path("parser.log"))}
print(json.dumps(dict(loaded=sorted(started), progress_markers=len(finished),
                      missing_markers=sorted(set(started)-set(finished)), database_return_code=row[0],
                      source=target[0], output_heap=row[1].strip(), sha256=hashes), indent=2))
