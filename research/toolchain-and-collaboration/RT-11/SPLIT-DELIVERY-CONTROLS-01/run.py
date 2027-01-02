#!/usr/bin/env python3
"""Run the preregistered synthetic Rust control using pinned native tools."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument("--rustc", type=Path, required=True)
ap.add_argument("--protocol", type=Path, default=Path(__file__).with_name("protocol.json"))
ap.add_argument("--protocol-commit", required=True)
a = ap.parse_args()
p = json.loads(a.protocol.read_text())
rustc = a.rustc.resolve(strict=True)
def digest(data):
    return hashlib.sha256(data).hexdigest()
def identity(path):
    data = path.read_bytes()
    return {"sha256": digest(data), "bytes": len(data)}
tools = {"rustc": rustc, "ld": Path("/usr/bin/ld"), "readelf": Path("/usr/bin/readelf"),
         "nm": Path("/usr/bin/nm"), "addr2line": Path("/usr/bin/addr2line")}
for k, sha in p["tools"].items():
    k = k.removesuffix("_sha256")
    if identity(tools[k])["sha256"] != sha:
        raise SystemExit("tool identity mismatch: " + k)
receipt = {"protocol_commit": a.protocol_commit, "protocol": identity(a.protocol),
           "tools": {k: identity(v) for k,v in tools.items()}, "runs": []}
def run(exe, args, cwd, log):
    t = time.perf_counter_ns()
    q = subprocess.run([str(exe), *args], cwd=cwd, text=True, errors="replace",
                       capture_output=True, timeout=p["timeout_seconds_per_command"])
    dt = time.perf_counter_ns() - t
    path = str(cwd)
    clean = lambda s: s.replace(path, "$CASE")
    row = {"tool": Path(exe).name, "args": list(args), "exit": q.returncode,
           "stdout": clean(q.stdout), "stderr": clean(q.stderr), "elapsed_ns": dt}
    log.append(row)
    return row
def ledger(cache, held):
    files = {}
    if cache.exists():
        for path in sorted(cache.rglob("*")):
            if path.is_file() and (path.name.endswith(".o") or path.name.endswith(".pre-lto.bc")):
                stream = path.open("rb")
                held.append(stream)
                st = os.fstat(stream.fileno())
                files[path.name] = {"device": st.st_dev, "inode": st.st_ino, "mtime_ns": st.st_mtime_ns,
                                    "bytes": st.st_size, "sha256": digest(stream.read())}
    return files
def sections(obj, records):
    data = obj.read_bytes()
    by_name = {}
    for line in records.splitlines():
        m = re.match(r"\s*\[\s*\d+\]\s+(\S+)\s+(\S+)\s+[0-9a-f]+\s+([0-9a-f]+)\s+([0-9a-f]+)", line)
        if m:
            name, typ, at, sz = m.groups()
            at, sz = int(at,16), int(sz,16)
            if typ != "NOBITS" and 0 < sz <= len(data)-at:
                by_name[name] = {"bytes": sz, "sha256": digest(data[at:at+sz])}
    return by_name
for seed in range(p["repetitions"]):
    with tempfile.TemporaryDirectory(prefix="rt11-debug-control-") as tmp:
        for profile, flags in p["profiles"].items():
            root = Path(tmp) / profile
            root.mkdir()
            lib="libbridge.rlib"
            fixture=p["fixture"]
            (root/"consumer.rs").write_text(fixture["consumer"])
            (root/"probe.rs").write_text(fixture["old_probe"])
            phases=[]; holds=[]
            try:
                for phase in p["phases"]:
                    v=1 if phase.endswith("v1") else 2
                    if phase=="fresh_v2":
                        shutil.rmtree(root/"cache",ignore_errors=True)
                    if phase in ("prime_v1","edit_v2"):
                        (root/"bridge.rs").write_text(fixture[f"bridge_v{v}"])
                    for name in ("consumer","consumer.dwp","probe"):
                        (root/name).unlink(missing_ok=True)
                    rec={"phase":phase,"v":v,"commands":[]}; phases.append(rec); log=rec["commands"]
                    if phase in ("prime_v1","edit_v2"):
                        b=run(rustc,["--edition=2021","--crate-type=rlib","--crate-name","bridge",
                                     "-C","opt-level=3","bridge.rs","-o",lib],root,log)
                        if b["exit"]!=0: continue
                    rec["archive"]=identity(root/lib)
                    c=run(rustc,p["fixed_flags"]+flags+["-C","incremental=cache",
                          "--extern","bridge="+lib,"consumer.rs","-o","consumer"],root,log)
                    if c["exit"]!=0: continue
                    rec["artifact"]=identity(root/"consumer")
                    rec["work_products"]=ledger(root/"cache", holds)
                    rec["runtime"]=run("./consumer",[],root,log)
                    sr=run(tools["readelf"],["-SW","consumer"],root,log)
                    rec["sections"]=sections(root/"consumer",sr["stdout"])
                    dwp=root/"consumer.dwp"
                    if dwp.is_file():
                        rec["companion"]=identity(dwp)
                        rec["cu_index"]=run(tools["readelf"],["--debug-dump=cu_index",dwp.name],root,log)
                    nm=run(tools["nm"],["-an","consumer"],root,log)
                    marker = re.search(r"^([a-f0-9]+) [Tt] debug_marker$",nm["stdout"],re.M)
                    if marker:
                        rec["marker_address"]=marker.group(1)
                        rec["line"]=run(tools["addr2line"],["-f","-e","consumer",marker.group(1)],root,log)
                        rec["inline_line"]=run(tools["addr2line"],["-i","-f","-e","consumer",marker.group(1)],root,log)
                    probe=run(rustc,["--edition=2021","--extern","bridge="+lib,"probe.rs","-o","probe"],root,log)
                    rec["old_api"]=probe
                    if probe["exit"]==0:
                        rec["old_api_run"]=run("./probe",[],root,log)
                    # Preserve a compact independent inventory while avoiding archived system symbol noise.
                    nm["stdout"]="\n".join(l for l in nm["stdout"].splitlines() if "debug_marker" in l)
            finally:
                for f in holds: f.close()
            receipt["runs"].append({"repetition":seed,"profile":profile,"phases":phases})
print(json.dumps(receipt,sort_keys=True, indent=2))
