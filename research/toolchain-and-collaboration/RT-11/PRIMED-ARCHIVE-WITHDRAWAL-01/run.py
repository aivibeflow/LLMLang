"""From repository root: python3 -B <study>/run.py SERVER NEW.json.gz"""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import runpy
import shutil
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import monotonic_ns

HERE = Path(__file__).resolve().parent
PIN = "d0fb715da990e7771cbad0451f77566bc80883d5"
PLAN = json.loads((HERE / "schedule.json").read_bytes())
old = runpy.run_path(str(HERE.parent / "ORDINARY-COMPILED-ACTION-BOUNDARY-01/run.py"))
prior = runpy.run_path(str(old["PRIOR"]))
from c_import_target import PLAIN, binding, declaration, local, make_archive

invoke = old["invoke"]
fixture = old["FIXTURE"]
assert fixture == json.loads((HERE / PLAN["fixture"]).read_bytes())
del fixture["versions"]["3"]
original = prior["export"]


def exports(name, package, provided):
    ops = original(name, package, provided)
    if name == "entry":
        ops += [PLAIN, declaration("transform", "transform", "librtprobe.a"),
                *binding("transform", target=True),
                {"op": "put_function", "id": "reenter", "signature": "(value: I32) -> I32",
                 "canonical_body": "{ action_consumer::transform(value) }",
                 "provided_contract": local("plain")}, *binding("reenter", exported=True)]
    return ops


def verify(client, work, caller, ids, expected):
    return client.call("verify_workspace", prior["scope"](work))


def describe(path, include=False):
    stat = path.stat()
    data = path.read_bytes()
    record = dict(inode=stat.st_ino, size=len(data), mtime=stat.st_mtime_ns,
                  sha256=old["sha"](data), gnu=invoke("sha256sum", path))
    if include:
        record["hex"] = data.hex()
    return record


def inventory(state, held):
    products = {str(p): describe(p, p.suffix == ".h")
                for p in sorted((state / "artifacts").rglob("*")) if p.is_file()}
    descriptors = {key: describe(Path(f"/proc/{os.getpid()}/fd/{f.fileno()}"), key == "header")
                   for key, f in held.items()}
    archive = state / PLAN["installed"]
    return dict(products=products, held=descriptors,
                archive=describe(archive, True) if archive.is_file() else None)


PROBE = """
import ctypes, json, sys
lib = ctypes.CDLL(sys.argv[1])
scalar = lib.llmlang_c_contract_observation
scalar.argtypes = []
scalar.restype = ctypes.c_int64
native = lib.llmlang_c_reenter
native.argtypes = [ctypes.c_int32]
native.restype = ctypes.c_int32
print(json.dumps([scalar(), native(int(sys.argv[2]))]))
"""


def probe(path):
    args = [sys.executable, "-B", "-c", PROBE, path, str(PLAN["probe_argument"])]
    try:
        p = subprocess.run(args, timeout=30, capture_output=True, text=True)
        return dict(path=path, exit=p.returncode, stdout=p.stdout, stderr=p.stderr)
    except subprocess.TimeoutExpired:
        return dict(path=path, timeout=True)


def attempt(data, view, folder, pair, role, held):
    session, _, timing, proof = view
    state = session.state_dir = folder / "state"
    phase = pair["phase"]
    subject = data["authored"][pair["version"]]
    request = fixture["build"] | {"snapshot_id": subject["consumer"]["snapshot_id"]}
    row = dict(phase=phase, role=role, state=str(state), request=request, imports=[],
               archive_ns=None, probes=[])
    data["rows"].append(row)
    if role == "fresh" or phase in ("prime", "edit"):
        for kind in ("provider", "consumer"):
            package = subject[kind]
            args = {"path": package["package_path"]}
            imported = session.call("import_package", args)
            row["imports"].append([args, imported])
            assert imported["snapshot_id"] == package["snapshot_id"]

    action = pair["warm"] if role == "warm" else ("install" if pair["input"] else "absent")
    if action == "install":
        source = PLAN["sources"][pair["input"]]
        start = monotonic_ns()
        try:
            archive = make_archive(folder, "rtprobe", source)
            session.install_archives(archive)
        finally:
            row["archive_ns"] = monotonic_ns() - start
        row["source"] = (folder / "rtprobe.c").read_text()
        row["prepared"] = describe(archive, True)
    elif action == "unlink":
        (state / PLAN["installed"]).unlink()

    row["before"] = inventory(state, held)
    t0, p0 = timing.stat().st_size, proof.stat().st_size
    start = monotonic_ns()
    try:
        raw = row["raw"] = session.client.call_tool("build_package", request)
    finally:
        row["rpc_ns"] = monotonic_ns() - start
        row["timing"] = old["read_log"](timing, t0)
        row["proof"] = old["read_log"](proof, p0)
        row["after"] = inventory(state, held)
    response = raw.get("structuredContent")
    if response is None:
        response = json.loads(raw["content"][0]["text"])
    row["verdict"] = "refused" if raw.get("isError") else "delivered"
    paths = {k: response[k] for k in ("artifact", "header") if k in response}
    candidates = set()
    if "artifact" in paths:
        candidates.add(paths["artifact"])
    if phase == "withdraw" and "artifact" in held:
        candidates.add(held["artifact"].name)
    row["probes"] = [probe(path) for path in sorted(candidates) if Path(path).is_file()]
    return paths


def series(data, root, server, rustc):
    prior.update(export=exports, verify=verify)
    subjects = data["authored"] = old["author"](prior, server, rustc, root / "author")
    for subject in subjects.values():
        subject["rules"] = old["published_rows"](subject["provider"], ["contract_rules"])
        for kind in ("provider", "consumer"):
            folder = Path(subject[kind]["package_path"])
            subject[kind + "_files"] = {str(p.relative_to(folder)): p.read_bytes().hex()
                                        for p in sorted(folder.rglob("*")) if p.is_file()}
    data["setup_ns"] = monotonic_ns() - data["start_ns"]
    with ExitStack() as stack:
        warm = stack.enter_context(old["daemon"](server, rustc, root / "warm"))
        held = {}
        for pair in PLAN["pairs"]:
            phase = pair["phase"]
            left = attempt(data, warm, root / "warm", pair, "warm", held)
            if phase == "repeat":
                for key, path in left.items():
                    held[key] = stack.enter_context(open(path, "rb"))
            with old["daemon"](server, rustc, root / phase) as fresh:
                right = attempt(data, fresh, root / phase, pair, "fresh", {})
                comparison = {}
                for key in left.keys() & right.keys():
                    a, b = Path(left[key]).read_bytes(), Path(right[key]).read_bytes()
                    comparison[key] = {"equal": a == b}
                    if a != b:
                        comparison[key].update(warm=a.hex(), fresh=b.hex())
                data["comparisons"][phase] = comparison


def expired(*_):
    raise TimeoutError("series exceeded 300 seconds")


def main():
    server, dest = [Path(arg).resolve() for arg in sys.argv[1:]]
    os.environ.pop("LIBRARY_PATH", None)
    data = dict(start_ns=monotonic_ns(), protocol=PIN, rows=[], comparisons={})
    with dest.open("xb") as output:
        signal.signal(signal.SIGALRM, expired)
        signal.alarm(300)
        try:
            if not __debug__:
                raise RuntimeError("enable Python assertions")
            data["scripts"] = {p: old["sha"]((HERE / p).read_bytes()) for p in ("run.py", "audit.py")}
            data["revision"] = invoke("git", "rev-parse", "HEAD")
            invoke("git", "merge-base", "--is-ancestor", PIN, "HEAD")
            invoke("git", "diff", "--exit-code", PLAN["baseline"], "--", "draft",
                   str(old["HERE"]), str(old["PRIOR"]), str(HERE / PLAN["fixture"]))
            invoke("git", "diff", "--exit-code", PIN, "--", str(HERE / "schedule.json"),
                   str(HERE / "protocol.md"))
            invoke("git", "diff", "--exit-code", "HEAD", "--", str(HERE))
            data["fallback"] = invoke("cc", "-print-file-name=librtprobe.a")
            assert not Path(data["fallback"]).is_file()
            rustc = Path(invoke("rustup", "which", "rustc"))
            data["tools"] = {}
            for name in ("cc", "ar", "ld", "sha256sum", "dotnet", "boogie", "z3",
                         sys.executable, str(rustc), str(server)):
                path = Path(shutil.which(name)).resolve()
                info = data["tools"][name] = {"path": str(path), "sha256": old["sha"](path.read_bytes())}
                if name != str(server):
                    info["version"] = invoke(path, "/version" if name == "boogie" else "--version")
            with TemporaryDirectory(dir=dest.parent) as scratch:
                series(data, Path(scratch), server, rustc)
        except BaseException as error:
            data["failure"] = repr(error)
            raise
        finally:
            signal.alarm(0)
            data["total_ns"] = monotonic_ns() - data["start_ns"]
            output.write(old["serial"](data))


if __name__ == "__main__":
    main()
