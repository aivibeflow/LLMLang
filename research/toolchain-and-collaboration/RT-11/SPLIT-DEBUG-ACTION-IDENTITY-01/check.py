"""Compare exact ordinary Linux executable deliveries under two real packaging tools."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import shlex
import shutil
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch
from zlib import crc32


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
TESTS = Path("draft/build/server/tests")
TRACE = Path("research/toolchain-and-collaboration/RT-11/CONSUMED-CONTRACT-SHARED-LIBRARY-01/trace_rustc.py")
PACKAGES = (Path("draft/packages/builtin"), Path("draft/packages/syscalls"),
            Path("draft/examples/0009-syscall-hello-world"))
ELF_HEADER = struct.Struct("<16sHHIQQQIHHHHHH")
SECTION = struct.Struct("<IIQQQQIIQQ")
HELLO = [0, "Hello, world!\n", ""]


def identity(path):
    """Record the exact bytes in each named file."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def check_inputs(repo, server):
    """Pin the compiled server, observer and entire maintained SPG input trees."""
    base = PROTOCOL["baseline"]
    assert identity(server)["sha256"] == PROTOCOL["server_sha256"]
    assert not subprocess.check_output(["git", "-C", repo, "diff", "--name-only", PROTOCOL["server_source"],
                                        base, "--", "draft/build/server/Cargo.lock", "draft/src/server", "draft/src/library"])
    harness = [TESTS / name for name in ("mcp_e2e.py", "mcp_test_daemon.py")]
    paths = [TRACE, *harness, Path("draft/build/server/mcp_client.py"), *PACKAGES]
    files = subprocess.check_output(["git", "-C", repo, "ls-tree", "-rz", "--name-only", base, "--", *paths])
    rows = {}
    for path in (value.decode() for value in files.split(b"\0") if value):
        raw = subprocess.check_output(["git", "-C", repo, "show", f"{base}:{path}"])
        assert raw == (repo / path).read_bytes(), path
        rows[path] = sha256(raw).hexdigest()
    assert str(TRACE) in rows and all(any(path.startswith(str(package) + "/") for path in rows) for package in PACKAGES)
    return rows


def sections(path):
    """Independently extract named sections from a little-endian x86-64 ELF."""
    data = path.read_bytes()
    header = ELF_HEADER.unpack_from(data)
    assert header[0][:6] == b"\x7fELF\x02\x01" and header[2] == 62 and header[-3] == SECTION.size
    shoff, size, count, names = header[6], header[-3], header[-2], header[-1]
    rows = [SECTION.unpack_from(data, shoff + size * index) for index in range(count)]
    _, _, _, _, start, length, *_ = rows[names]
    names = data[start:start + length]
    return {names[name:names.index(b"\0", name)].decode(): data[offset:offset + size]
            for name, kind, flags, addr, offset, size, *_ in rows if kind != 8}


def delivery(binary, debug):
    """Check the exact SHA-bearing filename, embedded debuglink CRC and executable behavior."""
    primary = sections(binary)
    sidecar = sections(debug)
    assert ".debug_info" not in primary and ".symtab" not in primary
    assert ".debug_info" in sidecar and ".symtab" in sidecar
    sha = identity(debug)
    assert debug.name == f"{binary.name}.{sha['sha256']}.debug"
    content = primary[".gnu_debuglink"]
    name = content[:content.index(b"\0")]
    aligned = (len(name) + 4) & ~3
    assert not any(content[len(name):aligned]) and aligned + 4 == len(content)
    embedded, = struct.unpack_from("<I", content, aligned)
    assert (name.decode(), embedded) == (debug.name, crc32(debug.read_bytes()))
    observed = subprocess.run([binary], capture_output=True, text=True, timeout=10)
    outcome = [observed.returncode, observed.stdout, observed.stderr]
    assert outcome == HELLO
    return {"primary": identity(binary), "debug": sha, "text_sha256": sha256(primary[".text"]).hexdigest(),
            "debuglink": {"name": name.decode(), "crc32": f"{embedded:08x}"}, "outcome": outcome}


def wrapped(program, script):
    """Materialize a pass-through executable for an existing supported tool override."""
    program.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(script)]) + ' "$@"\n')
    program.chmod(0o700)


def ordinary(mcp, args, directory, tools):
    """Use the same build request across warm, retained-restart and fresh catalogs."""
    trace_wrapper, obj_wrapper = directory / "rustc", directory / "objcopy"
    wrapped(trace_wrapper, args.checkout / TRACE)
    wrapped(obj_wrapper, HERE / "observe_objcopy.py")
    compiler_log, packager_log = directory / "rustc.jsonl", directory / "objcopy.jsonl"
    raw = directory / "unstripped"
    base = {"RUSTC": str(trace_wrapper), "LLMLANG_SHARED_REAL_RUSTC": str(args.rustc),
            "LLMLANG_SHARED_COMPILER_JOURNAL": str(compiler_log), "OBJCOPY": str(obj_wrapper),
            "LLMLANG_DEBUG_OBJCOPY_LOG": str(packager_log), "LLMLANG_DEBUG_UNSTRIPPED": str(raw)}
    rows = {}
    expected_request = None

    def run(which, state, repeats):
        nonlocal expected_request
        tool = tools[which]
        with patch.dict(os.environ, base | {"LLMLANG_DEBUG_REAL_OBJCOPY": str(tool)}):
            try:
                with mcp.server(args.server, state) as client:
                    for package in PACKAGES:
                        imported = client.call("import_package", {"path": str(args.checkout / package)})
                        assert imported["verification_status"] == "unchecked"
                    request = {"snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": False}
                    if expected_request is None:
                        expected_request = request
                    assert expected_request == request
                    for label in repeats:
                        compiler_log.write_text("")
                        packager_log.write_text("")
                        output = client.call("build_package", request)
                        compiler = [row for line in compiler_log.read_text().splitlines()
                                    if (row := json.loads(line)).get("source") == "package.rs"]
                        trace = [json.loads(line) for line in packager_log.read_text().splitlines()]
                        assert len(compiler) == 1 and output["snapshot_id"] == request["snapshot_id"]
                        assert [row["phase"] for row in trace] == ["extract", "link"]
                        assert {row["tool_basename"] for row in trace} == {tool.name}
                        assert output["verification_status"] == "unchecked" and "runtime_provider" not in output
                        binary, sidecar = Path(output["artifact"]), Path(output["debug_artifact"])
                        rows[label] = delivery(binary, sidecar) | {"compiler": compiler, "objcopy": trace,
                                                                  "unstripped": identity(raw), "tool": which}
                        if label == "gnu_initial":
                            shutil.copy2(raw, directory / "matched-unstripped")
                        binary.unlink()
                        sidecar.unlink()
            finally:
                mcp.stop_suite_daemon(state)

    run("gnu", directory / "retained", ("gnu_initial", "gnu_repeat"))
    run("llvm", directory / "retained", ("llvm_retained",))
    run("llvm", directory / "clean-llvm", ("llvm_fresh",))
    run("gnu", directory / "clean-gnu", ("gnu_fresh",))
    return expected_request, rows


def direct(directory, tools, binary_name):
    """Repeat both packaging tools with one exact retained unstripped primary."""
    original = directory / "matched-unstripped"
    binary = directory / binary_name
    result = []
    for which, tool in tools.items():
        for _ in range(2):
            shutil.copy2(original, binary)
            assert identity(original) == identity(binary)
            debug = directory / "unlinked.debug"
            subprocess.run([tool, "--only-keep-debug", binary, debug], check=True, timeout=10)
            renamed = binary.with_name(f"{binary.name}.{identity(debug)['sha256']}.debug")
            debug.rename(renamed)
            subprocess.run([tool, "--strip-all", f"--add-gnu-debuglink={renamed}", binary], check=True, timeout=10)
            result.append(delivery(binary, renamed) | {"tool": which, "unstripped": identity(original)})
            binary.unlink()
            renamed.unlink()
    return result


def tool_identity(path, option="--version"):
    """Bind the measured tool image and version string."""
    version = subprocess.check_output([path, option], text=True).splitlines()
    return identity(path) | {"version": version}


def main():
    """Replay the normal Toolchain and isolate observed differences in packaging."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    for tool in ("server", "rustc", "gnu", "llvm"):
        parser.add_argument(f"--{tool}", type=Path, required=True)
    args = parser.parse_args()
    for name in vars(args):
        setattr(args, name, getattr(args, name).resolve(strict=True))
    pins = check_inputs(args.checkout, args.server)
    tools = {name: getattr(args, name) for name in ("gnu", "llvm")}
    sys.path.insert(0, str(args.checkout / TESTS))
    import mcp_e2e as mcp

    try:
        with TemporaryDirectory(prefix="llmlang-debug-action-") as temporary:
            scratch = Path(temporary)
            request, rows = ordinary(mcp, args, scratch, tools)
            data = direct(scratch, tools, f"{request['snapshot_id']}-{request['target']}")
    finally:
        mcp.shutdown_suite_daemons()
    print(json.dumps({"ordinary": rows, "direct": data, "request": request, "baseline": PROTOCOL["baseline"],
                      "pin_sha256": pins, "server": identity(args.server), "rustc": tool_identity(args.rustc),
                      "objcopy": {name: tool_identity(path) for name, path in tools.items()},
                      "runner": identity(Path(__file__)), "observer": identity(HERE / "observe_objcopy.py"),
                      "python_seed": os.environ.get("PYTHONHASHSEED")}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
