"""Execute the same descriptor replacement witness across pinned Linux and WASI artifacts."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory, TemporaryFile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = ROOT / "research/compiler-and-translation/RT-13"
PLAN = json.loads((HERE / "protocol.json").read_bytes())
PRIOR = RT / "POSITIONED-DESCRIPTOR-PORTABILITY-01"
SOURCES = ("case.h", "case.c", "linux.c", "wasi.c", "host.mjs")


def check_pins():
    """Verify external fixture files against their named baseline before any build."""
    hashes = {}
    for name in PLAN["pins_under_rt13"]:
        path = RT / name
        recorded = subprocess.check_output(
            ["git", "show", f'{PLAN["baseline"]}:{path.relative_to(ROOT)}'], cwd=ROOT)
        assert recorded == path.read_bytes(), name
        hashes[name] = sha256(recorded).hexdigest()
    return hashes


def guest_calls(text):
    """Retain actual QEMU return values and slots without addresses or process IDs."""
    rows = []
    pattern = r"\d+\s+(dup2|dup3|read|close|fcntl|fcntl64)\((.*)\)\s+=\s+(-?\d+)(?:\s+errno=(\d+)\s+.*)?"
    for line in text.splitlines():
        match = re.fullmatch(pattern, line)
        if not match:
            continue
        name, arguments, result, error = match.groups()
        operands = arguments.split(",")
        fd = int(operands[0])
        if fd not in (0, 1, 2147483647):
            continue
        other = int(operands[1]) if name in ("dup2", "dup3") else None
        rows.append([name.removesuffix("64"), fd, other, int(result), int(error or 0)])
    return rows


def execute(args, temp, profile, artifact, runtime, mode, spec, data, *, missing=False):
    """Use separate real file descriptions whose offsets the Python parent still observes."""
    source, destination = temp / "source.fixture", temp / "destination.fixture"
    sent = PLAN["destination_ascii"].encode("ascii")
    source.write_bytes(data)
    destination.write_bytes(sent)
    values = [str(mode), str(spec[0]), str(spec[1]), str(int(spec[2]))]
    is_wasm = profile.startswith("wasm32")
    is_guest = runtime["scope"] == "qemu-linux-user-to-host-kernel"
    kwargs = {"capture_output": True, "encoding": "utf-8", "check": True, "timeout": 15}
    with source.open("rb") as first, destination.open("rb") as second:
        if is_wasm:
            argv = [args.node, "--no-warnings", HERE / "host.mjs", artifact,
                    str(first.fileno()), str(second.fileno()), *values, str(int(missing))]
            child = subprocess.run(argv, pass_fds=(first.fileno(), second.fileno()), **kwargs)
            assert not child.stderr
            result = json.loads(child.stdout)
        else:
            with TemporaryFile(dir=temp) as log:
                argv = [artifact, *values, str(log.fileno())]
                if is_guest:
                    target = runtime["target"]
                    qemu = args.qemu_aarch64 if target.startswith("aarch64") else args.qemu_riscv64
                    argv = [qemu, "-L", args.sysroots / target, "-strace", *argv]
                child = subprocess.run(argv, stdin=first, stdout=second, pass_fds=(log.fileno(),),
                                       encoding="utf-8", stderr=subprocess.PIPE, timeout=15, check=True)
                log.seek(0)
                result = json.load(log)
                assert is_guest or not child.stderr
                if is_guest:
                    result["syscalls"] = guest_calls(child.stderr)
                    assert result["syscalls"]
        result["parent_offsets"] = [os.lseek(file.fileno(), 0, os.SEEK_CUR)
                                    for file in (first, second)]
    result["file_bytes"] = [source.read_bytes().hex(), destination.read_bytes().hex()]
    assert result["file_bytes"] == [data.hex(), sent.hex()]
    return result


def tools(options):
    """Derive the already selected exact tool bundle and match prior tool identities."""
    bundle = options.tool_root / "qemu-10.0.13/usr"
    paths = {
        "gcc": Path("/usr/bin/gcc"), "clang": bundle / "bin/clang-19",
        "linker": bundle / "bin/ld.lld-19", "wasm_ld": bundle / "lib/llvm-19/bin/wasm-ld",
        "node": Path(shutil.which("node")), "readelf": Path("/usr/bin/readelf"),
        "qemu_aarch64": bundle / "bin/qemu-aarch64", "qemu_riscv64": bundle / "bin/qemu-riscv64",
    }
    prior = json.loads((PRIOR / "raw-observation.json").read_bytes())
    linux = runpy.run_path(str(RT / "REAL-DESCRIPTOR-LINUX-USER-01/run.py"))
    identity = linux["file_identity"]
    receipts = {name: identity(path) for name, path in paths.items()}
    clang_libraries = bundle / "lib/x86_64-linux-gnu"
    receipts["clang_cpp"] = identity(clang_libraries / "libclang-cpp.so.19.1")
    assert all(row["sha256"] == prior["tools"][role]["sha256"] for role, row in receipts.items())
    paths["clang_libraries"] = clang_libraries
    paths["sysroots"] = options.tool_root / "llmlang-cross-sysroots/usr"
    return argparse.Namespace(**paths), prior, linux, receipts


def run(options):
    """Build each exact profile once and collect the finite operation matrix."""
    pins = check_pins()
    args, prior, linux, tool_receipts = tools(options)
    builder = runpy.run_path(str(PRIOR / "check.py"))["build"]
    builder.__globals__["HERE"] = HERE
    lanes, artifacts, omitted = {}, {}, {}
    with TemporaryDirectory(prefix="llmlang-descriptor-interactions-", dir=options.scratch) as temp:
        work = Path(temp)
        for profile in PLAN["platforms"]:
            cell = work / profile
            cell.mkdir()
            artifact, runtime = builder(cell, profile, PLAN["compiler_level"], args, linux)
            previous, = [row for row in prior["lanes"]
                         if row["profile"] == profile and row["optimization"] == PLAN["compiler_level"]]
            assert runtime == previous["runtime"]
            artifacts[profile] = {"binary": linux["file_identity"](artifact), "runtime": runtime}
            is_wasm = profile.startswith("wasm32")
            for mode in ([1] if is_wasm else [0, 1]):
                key = profile + ("/move" if mode else "/duplicate")
                lanes[key] = {}
                for name, spec in PLAN["request_shapes"].items():
                    lanes[key][name] = {payload: execute(args, cell, profile, artifact, runtime, mode, spec,
                                                          data.encode("ascii"))
                                        for payload, data in PLAN["payload_ascii"].items()}
            if is_wasm:
                spec = PLAN["request_shapes"]["live_distinct"]
                omitted = {payload: execute(args, cell, profile, artifact, runtime, 1, spec,
                                            data.encode("ascii"), missing=True)
                           for payload, data in PLAN["payload_ascii"].items()}
    return {
        "baseline": PLAN["baseline"],
        "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
        "host": {"machine": platform.machine(), "kernel": platform.release(), "python": platform.python_version()},
        "pinned_fixtures": pins,
        "experiment_inputs": {name: linux["file_identity"](HERE / name) for name in SOURCES},
        "tools": tool_receipts,
        "artifacts": artifacts,
        "lanes": lanes,
        "omitted": omitted,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tool-root", required=True, type=Path)
    parser.add_argument("--scratch", default=Path("/dev/shm"), type=Path)
    print(json.dumps(run(parser.parse_args()), indent=2, sort_keys=True))
