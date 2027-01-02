"""Read completed heap evidence from the live Isabelle home and command logs."""
import hashlib
import json
import os
from pathlib import Path
import re
import sqlite3
import sys

home = Path(os.environ["USER_HOME"]) / ".isabelle/heaps/polyml-5.9.2_x86_64_32-linux"


def sha(path):
    with path.open("rb") as src:
        return hashlib.file_digest(src, "sha256").hexdigest()


for arg in sys.argv[1:]:
    path = Path(arg)
    text = path.read_text()
    summaries = {}
    for name in re.findall(r"^Building (\S+) \.\.\.$", text, re.M):
        start = re.findall(rf"^{re.escape(name)}: theory (\S+)$", text, re.M)
        done = re.findall(rf"^{re.escape(name)}: theory (\S+) 100% ", text, re.M)
        record = summaries[name] = dict(started=len(start), finished=len(done),
                                        pending=sorted(set(start) - set(done)))
        if not re.search(rf"^Finished {re.escape(name)} \(", text, re.M):
            record["verdict"] = "unresolved"
            continue
        block = text.split(f"Building {name} ...", 1)[1].split(f"Finished {name} (", 1)[0]
        if "Missing session sources entry" in block or "Consumer thread failure" in block:
            record["verdict"] = "unresolved source diagnostic"
            continue
        if len(set(start)) != len(start) or sorted(start) != sorted(done):
            raise ValueError(name + " incomplete or duplicate theory trace")
        db = home / "log" / (name + ".db")
        heap = home / name
        with sqlite3.connect(db.as_uri() + "?mode=ro&immutable=1", uri=True) as conn:
            result = conn.execute("select return_code,output_heap from isabelle_session_info "
                                  "where session_name=?", (name,)).fetchall()
            if len(result) != 1 or result[0][0] != 0 or not result[0][1] or not heap.stat().st_size:
                raise ValueError(name + " missing verdict or heap")
            if conn.execute("pragma quick_check").fetchall() != [("ok",)]:
                raise ValueError(name + " corrupt database")
        record.update(return_code=0, output_heap=result[0][1].strip(), database_sha256=sha(db),
                      heap_sha256=sha(heap), heap_bytes=heap.stat().st_size)
    print(json.dumps(dict(log=path.name, sha256=sha(path), sessions=summaries), indent=2))
