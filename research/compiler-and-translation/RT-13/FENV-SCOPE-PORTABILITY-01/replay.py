"""Build and execute the pinned floating environment fixture one cell at a time."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

SOURCE = Path(__file__).resolve().parent
PROFILES = {
    "x86_64": ([], r"\baddsd\b", "/lib64/ld-linux-x86-64.so.2"),
    "aarch64": (["-march=armv8-a"], r"\bfadd\s+d", "/lib/ld-linux-aarch64.so.1"),
    "riscv64": (["-march=rv64gc", "-mabi=lp64d"], r"\bfadd\.d\b", "/lib/ld-linux-riscv64-lp64d.so.1"),
}


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tools", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    tools = args.tools.resolve()
    qemu_root = tools / "qemu-10.0.13/usr"
    llvm = tools / "llvm-19/usr/lib/llvm-19/bin"
    clang = qemu_root / "lib/llvm-19/bin/clang"
    clang_libraries = qemu_root / "lib/x86_64-linux-gnu"
    lld = llvm / "ld.lld"
    objdump = llvm / "llvm-objdump"
    gcc = Path("/usr/bin/gcc")
    readelf = Path("/usr/bin/readelf")
    env = {key: value for key, value in os.environ.items()
           if not key.startswith(("LD_", "QEMU_")) and key != "GLIBC_TUNABLES"}
    env.update(LC_ALL="C", TZ="UTC")
    passes = (37, 91)
    args.output.mkdir(parents=True, exist_ok=True)
    evidence = {"files": {}, "tools": {}, "profiles": {}, "seeds": passes}

    def run(*argv, clang_env=False):
        process_env = {**env, "LD_LIBRARY_PATH": str(clang_libraries)} if clang_env else env
        result = subprocess.run(argv, env=process_env, check=True, timeout=20,
                                text=True, capture_output=True)
        if result.stderr:
            raise RuntimeError(f"Unexpected stderr from {argv}: {result.stderr}")
        return result.stdout

    for tool in (clang, lld, objdump, gcc, readelf):
        evidence["tools"][tool.name] = {
            "sha256": digest(tool),
            "version": run(tool, "--version", clang_env=tool == clang).splitlines()[0],
        }
    evidence["tools"]["libclang-cpp.so.19.1"] = {
        "sha256": digest(clang_libraries / "libclang-cpp.so.19.1"),
    }
    for name in ("op.c", "host.c", "protocol.json"):
        evidence["files"][name] = digest(SOURCE / name)

    for arch, (abi, opcode, interpreter) in PROFILES.items():
        native = arch == "x86_64"
        qemu = qemu_root / "bin" / f"qemu-{arch}"
        sysroot = tools / "llmlang-cross-sysroots/usr" / f"{arch}-linux-gnu"
        cc = [clang, f"--target={arch}-linux-gnu", *abi]
        sysroot_lib = sysroot / "lib"
        libs_prefix = Path("/lib/x86_64-linux-gnu") if native else sysroot_lib
        loader = Path(interpreter) if native else sysroot / interpreter.lstrip("/")
        libs = [libs_prefix / "libm.so.6", libs_prefix / "libc.so.6", loader]
        profile = evidence["profiles"][arch] = {
            "interpreter": interpreter,
            "runtime_libraries": {path.name: digest(path) for path in libs},
            "cells": {},
        }
        if not native:
            evidence["tools"][qemu.name] = {
                "sha256": digest(qemu),
                "version": run(qemu, "--version").splitlines()[0],
            }
            profile["crt"] = {name: digest(sysroot_lib / name)
                              for name in ("crt1.o", "crti.o", "crtn.o")}
        for opt in ("O0", "O2"):
            with tempfile.TemporaryDirectory(prefix="llmlang-fenv-cell-") as scratch:
                work = Path(scratch)
                optarg = f"-{opt}"
                ir = args.output.resolve() / f"{arch}-{opt}.ll"
                operation = work / "op.o"
                harness = work / "host.o"
                deps = work / "host.d"
                artifact = work / "fenv-scope"
                run(*cc, optarg, "-std=c17", "-ffp-model=strict", "-Werror", "-S", "-emit-llvm",
                    SOURCE / "op.c", "-o", ir, clang_env=True)
                ir_text = ir.read_text().replace(str(SOURCE) + "/", "")
                ir.write_text(ir_text)
                if not re.search(r"call double @llvm\.experimental\.constrained\.fadd\.f64"
                                 r'.*metadata !"round.dynamic", metadata !"fpexcept.strict"', ir_text):
                    raise RuntimeError(f"Strict dynamic operation missing in {arch}/{opt}")
                run(*cc, optarg, "-Werror", "-c", "-x", "ir", ir, "-o", operation, clang_env=True)
                include = [] if native else ["-isystem", sysroot / "include"]
                run(*cc, optarg, "-std=c17", "-Werror", *include, "-MD", "-MF", deps, "-c",
                    SOURCE / "host.c", "-o", harness, clang_env=True)
                header_paths = map(Path, deps.read_text().replace("\\\n", " ").split()[1:])
                headers = {}
                for path in header_paths:
                    if path != SOURCE / "host.c" and path.is_file():
                        name = str(path.relative_to(tools)) if path.is_relative_to(tools) else str(path)
                        headers[name] = digest(path)
                if native:
                    run(gcc, harness, operation, "-Wl,--build-id=none", "-lm", "-o", artifact)
                    command = [artifact]
                    loaded = run(loader, "--list", artifact)
                else:
                    run(lld, "--no-undefined", "--dynamic-linker", interpreter,
                        sysroot_lib / "crt1.o", sysroot_lib / "crti.o", harness, operation,
                        *libs[:2], "--as-needed", loader, sysroot_lib / "crtn.o", "-o", artifact)
                    command = [qemu, "-L", sysroot, artifact]
                    loaded = run(*command[:3], "-E", "LD_TRACE_LOADED_OBJECTS=1", artifact)
                for lib in libs[:2]:
                    match = re.search(rf"^\s*{re.escape(lib.name)} => (\S+) ", loaded, re.M)
                    if not match:
                        raise RuntimeError(f"{lib.name} missing from loaded dependency trace in {arch}")
                    observed = Path(match[1]) if native else sysroot / match[1].lstrip("/")
                    if digest(observed) != digest(lib):
                        raise RuntimeError(f"{lib.name} content mismatch in {arch}")
                elf = run(readelf, "-h", "-l", "-d", artifact)
                if f"Requesting program interpreter: {interpreter}]" not in elf:
                    raise RuntimeError(f"Interpreter mismatch for {arch}")
                disassembly = run(objdump, "--disassemble-symbols=add_runtime", "--no-show-raw-insn", artifact)
                instructions = [line.strip() for line in disassembly.splitlines()[3:] if re.search(opcode, line)]
                if len(instructions) != 1 or (arch == "riscv64" and instructions[0].count(",") != 2):
                    raise RuntimeError(f"Unexpected arithmetic instruction for {arch}/{opt}: {instructions}")
                for seed in passes:
                    path = args.output / f"{arch}-{opt}-{seed}.txt"
                    path.write_text(run(*command, str(seed)))
                profile["cells"][opt] = {
                    "artifact_sha256": digest(artifact),
                    "machine": re.search(r"^\s*Machine:\s*(.*)$", elf, re.M)[1],
                    "ir_sha256": digest(ir),
                    "loaded": [line.strip().split(" (")[0] for line in loaded.splitlines()
                               if "libm.so.6" in line or "libc.so.6" in line],
                    "headers": headers,
                    "add_instruction": instructions[0],
                    "raw_sha256": {
                        str(seed): digest(args.output / f"{arch}-{opt}-{seed}.txt") for seed in passes
                    },
                }
    (args.output / "receipts.json").write_text(json.dumps(evidence, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
