"""Run the registered bounded decoder on exact byte pairs and live typed ELF exports."""

import argparse
import ctypes
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic

from fixtures import cases, contexts

HERE = Path(__file__).resolve().parent
D = HERE.parent
ROOT = D.parents[2]
BASE = "1e31652d81ac6924b3729e7029aad6597d1b7da8"
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
import mcp_e2e as m


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compile_checker(lean, work, r):
    env = os.environ | {"LEAN_PATH": str(work)}
    leanc = lean.with_name("leanc")
    modules = ["Ordered", "Trace", "Strict", "Wire", "Dimacs", "Guards", "Bridge", "Main"]
    for module in modules:
        (src,) = (
            D.glob("*/" + module + ".lean")
            if module in ("Ordered", "Dimacs", "Guards")
            else [
                (
                    {
                        "Trace": D / "LLMLANG-LRAT-TRACE-01",
                        "Wire": D / "LLMLANG-LRAT-TRACE-01",
                        "Strict": D / "LRAT-CHECKER-BASELINE-01",
                    }.get(module, HERE)
                )
                / (module + ".lean")
            ]
        )
        shutil.copyfile(src, work / src.name)
        proc = subprocess.run(
            [lean, "-DwarningAsError=true", "-o", module + ".olean", "-c", module + ".c", src.name],
            cwd=work,
            env=env,
            capture_output=True,
            text=True,
            timeout=180,
        )
        r["modules"][module] = dict(
            path=str(src.relative_to(ROOT)), sha256=digest(src), log=proc.stdout + proc.stderr
        )
        if proc.returncode:
            raise RuntimeError(proc.stdout + proc.stderr)
        r["modules"][module]["c"] = digest(work / (module + ".c"))
    exe = work / "wire"
    subprocess.run(
        [leanc, "-O2", "-o", exe, *[f + ".c" for f in modules]], cwd=work, env=env, check=True, timeout=180
    )
    r["lean_elf"] = digest(exe)
    return exe


class Observe:
    def __init__(self, client, receipt):
        self.raw = client
        self.record = receipt

    def __getattr__(self, key):
        return getattr(self.raw, key)

    def call(self, op, args):
        if op == "commit_workspace":
            view = {"workspace_id": args["workspace_id"]}
            before = self.raw.call("inspect_workspace", view)
            req = args | {"evidence_policy": "strict"}
            errors = {
                tool: self.raw.call(tool, req, succeeds=False)
                for tool in ("verify_workspace", "commit_workspace")
            }
            after = self.raw.call("inspect_workspace", view)
            self.record["strict"] = dict(request=req, before=before, after=after, errors=errors)
            assert before == after
        out = self.raw.call(op, args)
        self.record["mcp"].append([op, args, out])
        return out


def collect(a, r, work):
    start = monotonic()
    exe = compile_checker(a.lean, work, r)
    r["compile_s"] = monotonic() - start
    rows = list(cases())
    vc = list(contexts())
    wires = [[list(q), list(p)] for _, q, p in rows] + [
        [list(q), list(p), c, s, m] for c, s, q, p, m, _ in vc
    ]
    data = b"".join(json.dumps(x, separators=(",", ":")).encode() + b"\n" for x in wires)
    run = monotonic()
    process = subprocess.run([exe], input=data, capture_output=True, timeout=180)
    r["execute_s"] = monotonic() - run
    r["status"] = process.returncode
    r["stderr"] = process.stderr.decode(errors="replace")
    r["responses"] = [json.loads(line) for line in process.stdout.splitlines()]
    r["inputs"] = wires
    r["names"] = [k for k, _, _ in rows] + [f"vc-{i}-{item[-1]}" for i, item in enumerate(vc)]
    assert not process.returncode and len(r["responses"]) == len(wires), r["stderr"]
    native = runpy.run_path(str(D / "LLMLANG-LRAT-NATIVE-TRACE-01/check.py"))
    elf = runpy.run_path(str(D / "LLMLANG-LRAT-MASK-01/check.py"))["elf_identity"]
    propagate = json.loads((D / "LLMLANG-LRAT-ORDERED-01/propagate.body.json").read_text())["canonicalBody"]
    assert sha256(propagate.strip().encode()).hexdigest() == "6155d8e617d7670ce5beabaf61dc350a7e860d4fea5ed93d1341c0754ed4e708"
    try:
        with m.server(a.server, work / "daemon", timeout=90) as client:
            live = Observe(client, r)
            start = monotonic()
            snapshot, r["ids"] = native["publish"](live, vars(m), propagate)
            r["publish_s"] = monotonic() - start
            for label in ("O0", "O3"):
                start = monotonic()
                args = dict(
                    snapshot_id=snapshot,
                    target="linux-x86_64",
                    artifact_kind="c_shared",
                    optimize=label == "O3",
                )
                result = live.call("build_package", args)
                path = Path(result["artifact"])
                ident = dict(
                    snapshot=snapshot, raw=digest(path), elf=elf(path, shutil.which("readelf")), outputs={}
                )
                r[label] = ident
                call = getattr(ctypes.CDLL(str(path)), native["SYMBOL"])
                call.argtypes = [ctypes.c_int64] * 15
                call.restype = ctypes.c_int64
                for name, (_, _, packet) in zip(
                    r["names"][: len(rows)], r["responses"][: len(rows)], strict=True
                ):
                    if packet and packet[3] is not None:
                        words = packet[3]
                        assert len(words) == 15 and all(0 <= n <= 96 for n in words)
                        ident["outputs"][name] = call(*words)
                ident["build_and_run_s"] = monotonic() - start
    finally:
        m.shutdown_suite_daemons()


def main():
    p = argparse.ArgumentParser()
    for arg in ("lean", "server", "out"):
        p.add_argument(arg, type=Path)
    a = p.parse_args()
    if not __debug__:
        p.error("needs assertions")
    a.server = a.server.resolve(strict=True)
    a.lean = a.lean.resolve(strict=True)
    subprocess.run(["git", "diff", "--exit-code", BASE, "--", "draft"], cwd=ROOT, check=True)
    files = [
        a.lean,
        a.lean.with_name("leanc"),
        a.server,
        Path(shutil.which("boogie")),
        Path(shutil.which("z3")),
        Path(m.__file__),
        HERE / "run.py",
        HERE / "fixtures.py",
        HERE / "protocol.md",
    ]
    r = dict(
        modules={},
        mcp=[],
        base=BASE,
        host=platform.platform(),
        pins={x.name: digest(x) for x in files},
        versions=[
            subprocess.check_output(cmd, text=True).splitlines()[0]
            for cmd in [
                [a.lean, "--version"],
                ["z3", "--version"],
                ["boogie", "-version"],
                ["rustc", "--version"],
            ]
        ],
        head=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
    )
    start = monotonic()
    try:
        with TemporaryDirectory() as tmp:
            collect(a, r, Path(tmp))
    except BaseException as exc:
        r["failure"] = str(exc)[:1000]
        raise
    finally:
        r["total_s"] = monotonic() - start
        a.out.write_bytes(gzip.compress(json.dumps(r, sort_keys=True).encode(), mtime=0))
        print(r["total_s"], len(r.get("responses", [])), len(r["mcp"]))


if __name__ == "__main__":
    main()
