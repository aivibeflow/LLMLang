"""Build a detached microbenchmark from exact stock encoder spans. Run on Linux."""
import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PREVIOUS = HERE.parent / "VCG-RECORD-CHECKER-PHASE-01"
BASE = "bc31783af0a3a690fe7b2d70046ba52172c9eb74"
SHA = "c998118dd449ebef9565496c9b99d2f0d1afc16347acf969008221805d931694"

def cut(s, a, b):
    if s.count(a) != 1:
        raise ValueError(a)
    i = s.index(a)
    return s[i:s.index(b, i)]

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out", type=Path, help="new private build/results directory")
    ap.add_argument("--prepare-only", action="store_true")
    args = ap.parse_args()
    out = args.out.resolve()
    out.mkdir(exist_ok=False)
    (out / "src").mkdir()
    source = (ROOT / "draft/src/server/state_solver.rs").read_bytes()
    if hashlib.sha256(source).hexdigest() != SHA:
        raise ValueError("unexpected state_solver.rs")
    src = source.decode()
    construction = cut(src, "fn evaluate_construction(", "fn assignment_value(")
    helper = cut(src, "fn invalid(", "fn field_type<") + cut(src, "fn value_at(", "fn prove(")
    prep = cut(construction, 'let construction = &job["construction"];', '    let staged_write')
    term = cut(construction, 'let predicate = term(', '        let certificate_route')
    build = cut(src, 'let query = format!', '    let values = models')
    code = (HERE / "bench.rs.in").read_text()
    for marker, body in [("HELPERS", helper), ("PREPARE", prep), ("TERM", term), ("ASSERT", build)]:
        if code.count("/*" + marker + "*/") != 1:
            raise ValueError(marker)
        code = code.replace("/*" + marker + "*/", body)
    (out / "src/main.rs").write_text(code)
    lock = ROOT / "draft/build/server/Cargo.lock"
    serde, = [x["version"] for x in tomllib.loads(lock.read_text())["package"] if x["name"] == "serde_json"]
    (out / "Cargo.toml").write_text('[package]\nname="rt33_encoder"\nversion="0.1.0"\nedition="2021"\n[dependencies]\nserde_json="=' + serde + '"\n')
    (out / "Cargo.lock").write_bytes(lock.read_bytes())
    if args.prepare_only:
        return
    rust = subprocess.check_output(["rustc", "-Vv"], text=True)
    if not rust.startswith("rustc 1.85.1 "):
        raise ValueError("Rust 1.85.1 required")
    subprocess.run(["cargo", "build", "--release"], cwd=out, check=True, timeout=300)
    # The first Cargo resolution removes unreachable lockfile entries. No
    # retained third-party crate may change version/source/checksum.
    def keys(p):
        return {(x["name"], x["version"], x.get("source"), x.get("checksum")) for x in tomllib.loads(p.read_text())["package"] if x.get("source")}
    if not keys(out / "Cargo.lock") <= keys(lock):
        raise ValueError("new dependency")
    target = out / "target/release/rt33_encoder"
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    runs = []
    for pair in range(6):
        for arm in (("ge", "gt") if pair % 2 == 0 else ("gt", "ge")):
            raw = subprocess.check_output([target, arm], text=True, timeout=10)
            runs.append(dict(pair=pair, arm=arm, observation=json.loads(raw)))
    result = dict(baseline=BASE, source_sha256=SHA, generated_sha256=hashlib.sha256(code.encode()).hexdigest(),
                  binary_sha256=hashlib.sha256(target.read_bytes()).hexdigest(), cpu=cpu,
                  rust=rust, runs=runs)
    (out / "raw.json").write_text(json.dumps(result, indent=2) + "\n")
if __name__ == "__main__":
    main()
