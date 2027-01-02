"""Build exact profile artifacts and exercise a real owned input pipe under each runtime."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
POSITIONED = RT / "POSITIONED-DESCRIPTOR-PORTABILITY-01"
LINUX = RT / "REAL-DESCRIPTOR-LINUX-USER-01"


def observe(argv, data, guest=False):
    """Queue one small actual pipe write, close the sole producer and execute the exact child."""
    read_end, write_end = os.pipe()
    try:
        try:
            assert len(data) <= os.fpathconf(write_end, "PC_PIPE_BUF")
            assert os.write(write_end, data) == len(data)
        finally:
            os.close(write_end)
        child = subprocess.run(argv, stdin=read_end, capture_output=True, text=True, check=True, timeout=20)
    finally:
        os.close(read_end)
    trace = []
    if guest:
        for line in child.stderr.splitlines():
            found = re.fullmatch(r"\d+ (read|close|fcntl|fcntl64)\((0|2147483647)(?:,.*)?\) = (-?\d+)(?: errno=(\d+) .*)?", line)
            if found:
                trace.append([found[1].removesuffix("64"), int(found[2]), int(found[3]), int(found[4] or 0)])
    else:
        assert not child.stderr, child.stderr
    return {"output": json.loads(child.stdout), "guest_syscalls": trace}


def main():
    """Keep artifact, dynamic loader and actual outcome identities linked."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("gcc", "clang", "clang-libraries", "linker", "wasm-ld", "node", "readelf",
                 "qemu-aarch64", "qemu-riscv64", "sysroots"):
        parser.add_argument(f"--{name}", type=lambda value: Path(value).absolute(), required=True)
    args = parser.parse_args()
    previous = json.loads((POSITIONED / "raw-observation.json").read_bytes())
    linux = runpy.run_path(str(LINUX / "run.py"))
    builder = runpy.run_path(str(POSITIONED / "check.py"))["build"]
    builder.__globals__["HERE"] = HERE
    identity = linux["file_identity"]
    assert all(identity(RT / name)["sha256"] == digest for name, digest in PLAN["inputs"].items())
    tools = {key: identity(getattr(args, key)) for key in ("gcc", "clang", "linker", "wasm_ld", "node",
                                                             "readelf", "qemu_aarch64", "qemu_riscv64")}
    tools["clang_cpp"] = identity(args.clang_libraries / "libclang-cpp.so.19.1")
    assert all(row["sha256"] == previous["tools"][name]["sha256"] for name, row in tools.items())
    states = {}
    with TemporaryDirectory(prefix="rt13-pipe-eof-") as directory:
        root = Path(directory)
        for name in PLAN["profiles"]:
            cell = root / name
            cell.mkdir()
            binary, runtime = builder(cell, name, PLAN["optimization"], args, linux)
            original, = [lane for lane in previous["lanes"]
                         if lane["profile"] == name and lane["optimization"] == PLAN["optimization"]]
            assert runtime == original["runtime"]
            guest = runtime["scope"] == "qemu-linux-user-to-host-kernel"
            if guest:
                target = runtime["target"]
                qemu = args.qemu_aarch64 if target.startswith("aarch64") else args.qemu_riscv64
                argv = [qemu, "-L", args.sysroots / target, "-strace", binary]
            elif name.startswith("wasm32"):
                argv = [args.node, "--no-warnings", HERE / "host.mjs", binary]
            else:
                argv = [binary]
            tests = {case: observe(argv, bytes.fromhex(data), guest) for case, data in PLAN["cases"].items()}
            missing = observe([*argv, "omit"], bytes.fromhex(PLAN["cases"]["five-byte"])) if name.startswith("wasm32") else None
            states[name] = {"artifact": identity(binary), "runtime": runtime, "cases": tests, "absent_import": missing}
    print(json.dumps({"protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
                      "host": {"architecture": platform.machine(), "kernel": platform.release()}, "tools": tools,
                      "inputs": {name: identity(HERE / name) for name in ("case.c", "case.h", "linux.c", "wasi.c", "host.mjs")},
                      "profiles": states}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
