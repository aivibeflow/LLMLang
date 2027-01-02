"""Build one MCP snapshot through two rustc backends."""
import hashlib
import itertools
import json
import os
from pathlib import Path
import platform
import subprocess as sp
import sys
import tempfile

D = Path(__file__).resolve().parent
ROOT = D.parents[3]
P = json.loads((D / "protocol.json").read_bytes())
BUILD = ROOT / "draft/build/server"
sys.path.insert(0, str(BUILD / "tests"))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


def call(*args, **kw):
    return sp.check_output(args, timeout=60, **kw).decode().strip()


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def operations():
    yield {"op": "set_version", "version": "1", "expected_version": None}
    yield {"op": "put_contract", "id": "plain", "rules": []}
    bodies = json.loads((D / "bodies.json").read_bytes())
    for key in ["seek", "shut", *bodies]:
        yield dict(op="put_interface", id=key+"api", name=key, public_contract=local("plain"))
    for osname, arch, abi, linkage, lib in [
        ("linux", "x86_64", "linux-x86_64-sysv", "static_archive", "rtcursor"),
        ("macos", "aarch64", "macos-aarch64-c", "system_library", "System"),
    ]:
        target = dict(os=osname, arch=arch)
        yield dict(op="put_import", id=osname, provider=dict(abi=abi, linkage=linkage, library=lib))
        for key, body, linux, apple in [("seek", "position", "rt_seek", "lseek"),
                                        ("shut", "release", "rt_close", "close")]:
            symbol = linux if osname == "linux" else apple
            foreign = {"foreign": {"import": local(osname), "symbol": symbol}}
            yield dict(op="put_function", id=key+osname, signature=bodies[body]["signature"],
                       canonical_body=foreign, provided_contract=local("plain"), **target)
            yield dict(op="bind", interface=local(key+"api"), implementation=local(key+osname),
                       expected_implementation=None, **target)
    for key, body in bodies.items():
        yield dict(op="put_function", id=key, signature=body["signature"],
                   canonical_body=body["canonicalBody"], provided_contract=local("plain"))
        yield dict(op="bind", interface=local(key+"api"), implementation=local(key),
                   expected_implementation=None)


def execute(row, artifact, lane, compiler):
    source = (D / "probe.rs").read_text()
    for key in ("position", "release"):
        source = source.replace("__"+key.upper()+"__", row["exports"]["cursor."+key])
    probe = lane / "probe.rs"
    probe.write_text(source)
    exe = lane / "observe"
    call(compiler, "--edition=2021", probe, "--extern", f"llmlang_native={artifact}", "-o", exe)
    row.update(consumer=digest(exe), traces=[])
    for at, shared in itertools.product([2, 6], [True, False]):
        path = lane / "file"
        path.write_bytes(b"abcdef")
        with path.open("r+b") as a, (os.fdopen(os.dup(a.fileno()), "r+b") if shared
                                     else path.open("r+b")) as b:
            fds = (a.fileno(), b.fileno())
            trace = json.loads(call(exe, *map(str, fds), str(at), pass_fds=fds))
            trace.extend(os.lseek(fd, 0, 1) for fd in fds)
            trace.append(path.read_text())
            row["traces"].append([("dup" if shared else "open")+str(at), trace])


def run(tmp, binary, result):
    with server(binary, tmp / "author", timeout=120) as client:
        ws = client.call("create_package", dict(name="cursor", language_version=P["edition"]))
        ops = list(operations())
        result["operations"] = ops
        edit = client.call("apply_change_set", apply_request(ws["workspace_id"], 0, "cursor", ops))
        pub = client.call("commit_workspace", scope(edit))
        package = Path(pub["package_path"])
        result.update(snapshot=pub["snapshot_id"], functions=json.loads((package/"functions.json").read_bytes()))
    for backend in P["backends"]:
        compiler = tmp / backend
        compiler.write_text(f"""#!/bin/sh
set -eu
if test -f package.rs; then cp package.rs "$RT13_SOURCE"; fi
exec rustc +{P['toolchain']} -Zcodegen-backend={backend} "$@"
""")
        compiler.chmod(0o755)
        os.environ["RUSTC"] = str(compiler)
        result[backend] = call(compiler, "-vV")
        for opt, target in itertools.product(P["optimize"], ["missing", *P["targets"]]):
            lane = tmp / f"{backend}-{opt}-{target}"
            lane.mkdir()
            src = lane / "emitted.rs"
            os.environ["RT13_SOURCE"] = str(src)
            row = dict(backend=backend, case=target)
            result["rows"].append(row)
            if target == "linux-x86_64":
                lib = lane / "native-libraries" / target
                lib.mkdir(parents=True)
                call("cc", "-fPIC", "-c", D/"provider.c", "-o", lane/"p.o")
                call("ar", "rcs", lib/"librtcursor.a", lane/"p.o")
                row["archive"] = digest(lib/"librtcursor.a")
            with server(binary, lane, timeout=120) as client:
                imported = client.call("import_package", {"path": str(package)})
                req = dict(target="linux-x86_64" if target=="missing" else target, optimize=opt,
                           artifact_kind="native", snapshot_id=imported["snapshot_id"])
                row["request"] = req
                reply = client.client.call_tool("build_package", req)
                data = reply.get("structuredContent") or json.loads(reply["content"][0]["text"])
                if src.exists():
                    row["source"] = digest(src)
                if reply.get("isError"):
                    row.update(error=data["code"], message=data["message"].replace(str(tmp), "<tmp>"))
                    continue
                artifact = Path(data["artifact"])
                row.update(artifact=digest(artifact), exports=data["exports"], imports=data["native_imports"],
                           snapshot=data["snapshot_id"], verification=data["verification_status"])
                row["headers"] = {n: sp.check_output(["ar", "p", artifact, n])[:20].hex()
                                  for n in call("ar", "t", artifact).splitlines() if n.endswith(".o")}
                if target == "linux-x86_64":
                    execute(row, artifact, lane, compiler)


if __name__ == "__main__":
    binary = BUILD / "target/debug/llmlang-server"
    result = dict(baseline=P["baseline"], server=digest(binary), host=platform.platform(),
                  python=sys.version, cc=call("cc", "--version"), rows=[],
                  inputs={n: digest(D/n) for n in ["run.py","protocol.json","provider.c","probe.rs","bodies.json"]})
    try:
        with tempfile.TemporaryDirectory() as name:
            run(Path(name), binary, result)
    finally:
        shutdown_suite_daemons()
        print(json.dumps(result, indent=2, sort_keys=True))
