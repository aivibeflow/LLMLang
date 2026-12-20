"""Replay the prior real file corpus on Linux guest ABIs in QEMU user mode."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
import re
import runpy
import shlex
import shutil
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parent / "REAL-DESCRIPTOR-LIFECYCLE-01"
BASELINE = json.loads((HERE / "criteria.json").read_text())
PINS = {
    "criteria.json": "8232f3751694371b5dd489a46ff639a0c03cbe64105b2ad5b090defd9cffd937",
    "native.c": "6fb0a85fd11f20b699d9104c0fbae99b70c24f6baa72795e21592482a04fc50c",
    "run.py": "b8b7775c2cc4cc5201e22e721f8fe365307ea84b6f0bc1951bacaefaf64ed4df",
    "evidence.json": "08de00cfd19dbdb52e2c236f0a6c2bb8b43d48b2fb974c50ad5f40f23d04cef8",
}


def file_identity(path):
    """Hash an exact file without copying tool and sysroot bytes."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def command(*argv, cwd=None, host_libraries=None):
    """Run tools with explicit builder or guest runtime environment settings."""
    env = {name: value for name, value in os.environ.items()
           if not name.startswith(("LD_", "QEMU_")) and name != "GLIBC_TUNABLES"}
    env["LC_ALL"] = "C"
    if host_libraries is not None:
        env["LD_LIBRARY_PATH"] = str(host_libraries)
    return subprocess.run(argv, check=True, capture_output=True, text=True, timeout=30, cwd=cwd, env=env)


def elf_machine(path):
    """Independently read the little-endian ELF64 machine identifier."""
    with path.open("rb") as stream:
        header = stream.read(20)
    assert header[:6] == b"\x7fELF\x02\x01", path
    return struct.unpack_from("<H", header, 18)[0]


def build(args, work, profile, root, level, resource):
    """Use the frozen source to build a dynamic Linux ELF for the selected ABI."""
    source = work / "native.c"
    shutil.copyfile(PREVIOUS / "native.c", source)
    assert file_identity(source)["sha256"] == PINS["native.c"]
    obj = work / "native.o"
    depfile = work / "native.d"
    command(args.clang, f"--target={profile['id']}", *profile["compiler_options"],
            "-isystem", root / "include", "-std=c17", f"-O{level}", "-Wall", "-Wextra", "-Werror",
            "-MD", "-MF", depfile.name, "-c", source.name, "-o", obj.name, cwd=work,
            host_libraries=args.clang_libraries)
    depnames = shlex.split(depfile.read_text().replace("\\\n", "").partition(":")[2])
    headers = {}
    for name in set(depnames) - {source.name}:
        path = Path(name)
        for label, base in (("sysroot", root / "include"), ("clang", resource)):
            if path.is_relative_to(base):
                headers[f"{label}/{path.relative_to(base)}"] = file_identity(path)
                break
        else:
            raise AssertionError(f"Unexpected header location {path}")

    lib = root / "lib"
    loader = profile["dynamic_interpreter"]
    library = lib / "libc.so.6"
    assert all(elf_machine(p) == profile["machine"] for p in (obj, library, root / loader[1:]))
    artifact = work / "descriptor"
    command(args.linker, "--no-undefined", "--dynamic-linker", loader, lib / "crt1.o",
            lib / "crti.o", obj, library, "--as-needed", root / loader[1:], lib / "crtn.o", "-o", artifact)
    assert elf_machine(artifact) == profile["machine"]
    assert f"[Requesting program interpreter: {loader}]" in command(args.readelf, "-lW", artifact).stdout
    dynamic = command(args.readelf, "-dW", artifact).stdout
    assert re.findall(r"\(NEEDED\).*\[([^]]+)\]", dynamic) == ["libc.so.6"], dynamic
    return artifact, headers


def loader_receipt(qemu, root, artifact):
    """Confirm the configured guest interpreter resolves the selected guest libc."""
    trace = command(qemu, "-L", root, "-E", "LD_TRACE_LOADED_OBJECTS=1", artifact).stdout
    loaded, = re.findall(r"libc\.so\.6\s*=>\s*(/[^ ]+)\s*\(", trace)
    assert file_identity(root / loaded[1:]) == file_identity(root / "lib/libc.so.6"), trace
    return loaded


def observe(qemu, root, artifact, work, case, initial, *, skip=False, trace=False):
    """Run a real guest libc case and separately read the observable file."""
    filename = work / "ordinary-file"
    filename.write_bytes(initial[case["access"]])
    tracing = ["-strace"] if trace else []
    process = command(qemu, "-L", root, *tracing, artifact, filename, case["access"], case["fd"],
                      str(case["length"]), str(int(skip)))
    observed = json.loads(process.stdout) | {"bytes": filename.read_bytes().hex()}
    assert trace or not process.stderr, process.stderr
    return observed, process.stderr


def observed_syscalls(trace, skip):
    """Independently check descriptor effects in the emulator's guest syscall trace."""
    matched, = re.findall(r"^\d+ write\((\d+),[^,\n]+,3\) = 3\s*$", trace, flags=re.MULTILINE)
    effects = []
    started = False
    for line in trace.splitlines():
        parsed = re.fullmatch(r"\d+ (write|close|fcntl(?:64)?)\(([^)]*)\) = (-?\d+)(?: errno=(\d+) .*)?", line.strip())
        if parsed is None:
            continue
        operation, arguments, result, error = parsed.groups()
        first, *rest = arguments.split(",")
        if first != matched:
            continue
        if operation == "write" and rest[-1] == "3":
            started = True
        if started:
            effect = {"call": operation, "result": int(result), "errno": int(error or 0)}
            if operation.startswith("fcntl"):
                assert rest[0] == "F_GETFD", line
                effect["request"] = rest[0]
            effects.append(effect)
    # The C harness closes a still-live descriptor after the probe outside the operation.
    want = [("write", 3, 0), ("fcntl", 0, 0), ("close", 0, 0)] if skip else [
        ("write", 3, 0), ("close", 0, 0), ("fcntl", -1, 9)]
    actual = [(item["call"].removesuffix("64"), item["result"], item["errno"]) for item in effects]
    assert actual == want, (actual, want, trace)
    return effects


def replay(args, work, oracle, historical, resource):
    """Check all cases and compare against the full prior observable Linux ledger."""
    results = []
    for profile in BASELINE["profiles"]:
        target = profile["id"]
        qemu = args.qemu_aarch64 if target.startswith("aarch64") else args.qemu_riscv64
        root = args.sysroots / target
        for level in BASELINE["optimization_levels"]:
            cell = work / f"{target}-O{level}"
            cell.mkdir()
            artifact, headers = build(args, cell, profile, root, level, resource)
            loaded = loader_receipt(qemu, root, artifact)
            rows = []
            for case in oracle["DEFINITION"]["cases"]:
                raw, _ = observe(qemu, root, artifact, cell, case, oracle["INITIAL"])
                expected = oracle["oracle"](case)
                previous, = [r for r in historical["results"] if r["profile"] == "linux-x86_64"
                             and r["optimization"] == level and r["case"] == case["id"]]
                assert raw == previous["raw"] and expected == previous["expected"], (target, level, case, raw)
                assert oracle["normalize"]("linux-x86_64", raw) == expected
                rows.append({"id": case["id"], "raw": raw, "expected": expected})

            case = oracle["DEFINITION"]["cases"][0]
            normal, trace = observe(qemu, root, artifact, cell, case, oracle["INITIAL"], trace=True)
            assert normal == rows[0]["raw"]
            success_trace = observed_syscalls(trace, skip=False)
            omitted, trace = observe(qemu, root, artifact, cell, case, oracle["INITIAL"], skip=True, trace=True)
            previous, = [r for r in historical["controls"] if r["profile"] == "linux-x86_64"
                         and r["optimization"] == level and r["control"] == "skip-close"]
            assert omitted == previous["raw"], (target, level, omitted)
            control_trace = observed_syscalls(trace, skip=True)
            runtime = {path: file_identity(root / path) for path in
                       [profile["dynamic_interpreter"][1:], loaded[1:], "lib/crt1.o", "lib/crti.o", "lib/crtn.o"]}
            results.append({"target": target, "level": level, "elf_machine": elf_machine(artifact),
                            "interpreter": profile["dynamic_interpreter"], "resolved_libc": loaded,
                            "runtime": runtime, "headers": headers, "artifact": file_identity(artifact),
                            "observations": rows, "guest_syscalls": success_trace,
                            "skipped_close": omitted, "skipped_guest_syscalls": control_trace})
    return results


def main():
    """Verify inherited input bytes and build twice in independent locations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("clang", "clang-libraries", "linker", "readelf", "qemu-aarch64", "qemu-riscv64", "sysroots"):
        parser.add_argument(f"--{name}", required=True, type=lambda value: Path(value).absolute())
    args = parser.parse_args()
    for name, digest in PINS.items():
        assert file_identity(PREVIOUS / name)["sha256"] == digest, name
    historical = json.loads((PREVIOUS / "evidence.json").read_text())
    oracle = runpy.run_path(str(PREVIOUS / "run.py"))
    resource = Path(command(args.clang, "-print-resource-dir", host_libraries=args.clang_libraries).stdout.strip())
    runs = []
    for _ in range(BASELINE["trials"]):
        with TemporaryDirectory(prefix="llmlang-descriptor-linux-user-") as scratch:
            runs.append(replay(args, Path(scratch), oracle, historical, resource))
    assert runs[0] == runs[1], "guest builds or observations differed across isolated replay directories"
    tools = {}
    for name in ("clang", "linker", "readelf", "qemu_aarch64", "qemu_riscv64"):
        path = getattr(args, name)
        libs = args.clang_libraries if name == "clang" else None
        tools[name] = file_identity(path) | {
            "version": command(path, "--version", host_libraries=libs).stdout.splitlines()[0]}
    tools["clang_cpp"] = file_identity(args.clang_libraries / "libclang-cpp.so.19.1")
    audit = json.loads((HERE / "matrix-audit.json").read_text())
    matrix = (HERE / audit["source"]).resolve()
    assert file_identity(matrix)["sha256"] == audit["source_sha256"]
    assert [row["id"] for row in audit["profiles"]] == [
        row["id"] for row in json.loads(matrix.read_text())["profiles"]]
    output = {"id": BASELINE["id"], "baseline": BASELINE["engineering_baseline"],
              "inputs": PINS, "tools": tools, "host": {"arch": platform.machine(), "kernel": platform.release(),
              "python": platform.python_version(), "libc": list(platform.libc_ver())},
              "replays": len(runs), "profiles": runs[0]}
    for name in ("criteria.json", "matrix-audit.json", "run.py"):
        output.setdefault("study_files", {})[name] = file_identity(HERE / name)
    print(json.dumps(output, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
