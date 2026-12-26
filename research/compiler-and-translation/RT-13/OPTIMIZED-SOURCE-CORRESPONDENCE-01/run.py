"""Collect both clean trials including failed phases. Run with python -B."""

import ctypes as ct
import gzip, json, os, re, runpy, shutil, subprocess, sys, tempfile, time, traceback
from contextlib import contextmanager
from hashlib import sha256
from pathlib import Path
from cases import BODY, FIELDS, INPUTS, SCALAR, RECORD, operations, oracle

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
OLD = HERE.parent / "PRODUCTION-READ-OCCURRENCE-SLICES-01"
extract = runpy.run_path(str(OLD / "capture.py"))["executable_range"]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, scope, connect_http, daemon


def ident(p):
    b = Path(p).read_bytes()
    return [len(b), sha256(b).hexdigest()]


def cmd(*args):
    return subprocess.check_output(args, timeout=90, text=True)


def now():
    return time.monotonic_ns() // 1000000


@contextmanager
def session(path, events, env):
    path.mkdir()
    with daemon(server, "--state-store", "json", "--state-dir", path, env=env) as (url, token), connect_http(
        url, token=token, timeout=90
    ) as client:

        def call(name, args):
            start = now()
            res = client.call_tool(name, args)
            data = res.get("structuredContent") or json.loads(res["content"][0]["text"])
            error = res.get("isError", False)
            events.append(dict(tool=name, args=args, error=error, result=data, ms=now() - start))
            if error:
                print(name, str(data)[:450], flush=True)
            return None if error else data

        yield call


def author(work, package, negative, row):
    with session(work / "state", row["events"], os.environ.copy()) as call:
        w = call("create_package", dict(name=package, language_version="2.5.8.1.1"))
        request = apply_request(w["workspace_id"], 0, "study", operations(package, negative))
        a = call("apply_change_set", request)
        if not a:
            return
        call("inspect_spg", dict(workspace_id=w["workspace_id"]))
        preview = call("verify_workspace", scope(a))
        commit = call("commit_workspace", scope(a))
        if not commit:
            return
        assert preview["report"]["ok"]
        folder = Path(commit["package_path"])
        row["tables"] = {str(p.relative_to(folder)): p.read_bytes().hex() for p in folder.rglob("*") if p.is_file()}
        return commit


def span(path, sym, nm):
    matches = [line.split() for line in nm.splitlines() if sym in line and len(line.split()) == 4]
    exact = [m for m in matches if m[-1] == sym]
    ((point, size, _, symbol),) = exact or matches
    addr, length = int(point, 16), int(size, 16)
    off, b = extract(path.read_bytes(), addr, length)
    assert len(b) == length > 0
    asm = cmd("objdump", "-dw", "-Mintel", f"--start-address={addr}", f"--stop-address={addr+length}", path)
    return dict(addr=addr, offset=off, symbol=symbol, code=b.hex(), asm=asm)


class Pair(ct.Structure):
    _fields_ = [("upper", ct.c_uint8), ("lower", ct.c_uint8)]


def execute(package, work, row, artifact, exports):
    row["artifact"] = ident(artifact)
    samples = INPUTS[package]
    outputs = row["outputs"] = {}
    if package == SCALAR:
        symbols = {k: exports[package + "." + k] for k in BODY}
        calls = "".join('println!("{:?}", llmlang_native::' + sym + "(n,d));" for sym in symbols.values())
        src = work / "call.rs"
        src.write_text(
            "fn main(){let cases:[(i64,i64);"
            + str(len(samples))
            + "]="
            + str(samples)
            + ";for(n,d) in cases{"
            + calls
            + "}}"
        )
        row["driver"] = src.read_text()
        target = work / "driver"
        lib = work / "libsubject.rlib"
        shutil.copyfile(artifact, lib)
        cmd(
            "rustc",
            "--edition=2021",
            "-C",
            "opt-level=0",
            "--extern",
            "llmlang_native=" + str(lib),
            src,
            "-o",
            target,
        )
        start = now()
        lines = cmd(target).splitlines()
        row["call_ms"] = now() - start
        row["lines"] = lines
        assert len(lines) == len(samples) * len(symbols)

        def parse(line):
            tag, payload = re.fullmatch(r"(Ok|Err)\(([^)]+)\)", line).groups()
            return int(payload) if tag == "Ok" else payload

        for i, k in enumerate(symbols):
            outputs[k] = list(map(parse, lines[i :: len(symbols)]))
    else:
        symbols = {k: "llmlang_c_" + k for k in FIELDS}
        target = work / "record.so"
        shutil.copyfile(artifact, target)
        lib = ct.CDLL(str(target))
        start = now()
        for k, sym in symbols.items():
            fn = getattr(lib, sym)
            fn.argtypes = [ct.c_uint8]
            fn.restype = Pair
            outputs[k] = [[v.upper, v.lower] for v in map(lambda args: fn(*args), samples)]
        row["call_ms"] = now() - start
    row["linked"] = ident(target)
    nm = cmd("nm", "-S", "--defined-only", target)
    row["spans"] = {}
    for k, sym in symbols.items():
        assert outputs[k] == [oracle(k, *args) for args in samples], k
        row["spans"][k] = span(target, sym, nm)


def build(work, package, commit, mode, row, baseline):
    work.mkdir()
    src = work / "package.rs"
    info = work / "cmd.json"
    if mode == "s":
        src.write_text(baseline["source"])
        args = baseline["args"].copy()
        args[-1:-1] = ["-C", "opt-level=s"]
        row["args"] = args
        actual = [a.replace("$SOURCE", str(work)).replace("$OUTPUT", str(work)) for a in args]
        assert actual[-1] == str(src)
        artifact = Path(actual[actual.index("-o") + 1])
        assert artifact.parent == work
        start = now()
        cmd("rustc", *actual)
        row["compile_ms"] = now() - start
        exports = baseline["exports"]
    else:
        wrapper = work / "rustc"
        wrapper.write_text(f"#!{sys.executable}\n" + (OLD / "trace_rustc.py").read_text())
        wrapper.chmod(0o700)
        env = dict(
            os.environ,
            RUSTC=str(wrapper),
            RT13_RUSTC=shutil.which("rustc"),
            RT13_GENERATED=str(src),
            RT13_COMMAND=str(info),
        )
        assert "RT13_LLVM" not in env
        with session(work / "state", row["events"], env) as call:
            loaded = call("import_package", dict(path=commit["package_path"]))
            assert loaded["snapshot_id"] == commit["snapshot_id"]
            req = dict(snapshot_id=loaded["snapshot_id"], target="linux-x86_64", optimize=mode == "3")
            if package == RECORD:
                req["artifact_kind"] = "c_shared"
            b = call("build_package", req)
            assert b["snapshot_id"] == loaded["snapshot_id"]
            artifact = Path(b["artifact"])
            exports = b["exports"]
            row["args"] = json.loads(info.read_text())["args"]
    row.update(exports=exports, source=src.read_text(), source_id=ident(src))
    execute(package, work, row, artifact, exports)


def trial(work, data):
    for package in INPUTS:
        for negative in ([None, "reverse", "lazy", "changed"] if package == SCALAR else [None, "swapped"]):
            key = negative or package
            folder = work / key
            folder.mkdir()
            row = data[key] = dict(events=[])
            try:
                commit = author(folder, package, negative, row)
                if not commit or negative:
                    continue
                profiles = row["profiles"] = {}
                for mode in ("0", "3", "s"):
                    dest = profiles[mode] = dict(events=[])
                    try:
                        build(folder / mode, package, commit, mode, dest, profiles["0"])
                    except Exception:
                        dest["failure"] = traceback.format_exc()
                        print(dest["failure"])
            except Exception:
                row["failure"] = traceback.format_exc()
                print(row["failure"])


if __name__ == "__main__":
    assert __debug__
    server = Path(sys.argv[1]).resolve()
    out = Path(sys.argv[2])
    tools = {name: ident(shutil.which(name)) for name in ["rustc", "nm", "objdump", "boogie", "z3"]}
    data = dict(server=ident(server), tools=tools, rustc=cmd("rustc", "-vV"), inputs=INPUTS, trials=[])
    assert data["rustc"].startswith("rustc 1.85.1 ")
    for i in range(2):
        with tempfile.TemporaryDirectory() as tmp:
            row = {}
            data["trials"].append(row)
            try:
                trial(Path(tmp), row)
            finally:
                out.write_bytes(gzip.compress(json.dumps(data, sort_keys=True).encode(), mtime=0))
        if any(
            ("profiles" not in row[k] or any("failure" in p for p in row[k]["profiles"].values()))
            for k in INPUTS
        ):
            break
