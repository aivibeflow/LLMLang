"""Build and execute identical positional descriptor core code across four profiles."""

import argparse
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
LINUX = HERE.parent / "REAL-DESCRIPTOR-LINUX-USER-01"
HOSTED = HERE.parent / "REAL-DESCRIPTOR-LIFECYCLE-01"
WARN = ["-std=c17", "-Wall", "-Wextra", "-Werror"]


def build(cell, profile, level, args, tools):
    """Bind built artifacts to the selected runtime instead of using an adjacent host type."""
    run, identity, machine = (tools[name] for name in ("command", "file_identity", "elf_machine"))
    artifact = cell / "observer"
    sources = (HERE / "case.c", HERE / "linux.c")
    if profile == "linux-x86_64-gcc":
        run(args.gcc, *WARN, f"-O{level}", *sources, "-o", artifact)
        assert machine(artifact) == 62
        libc = run("/usr/bin/ldd", artifact).stdout
        real_path, = re.findall(r"libc\.so\.6\s*=>\s*(/[^ ]+)\s*\(", libc)
        return artifact, {"machine": 62, "loader_libc": identity(Path(real_path)), "scope": "host-native-x86_64"}
    if profile == "wasm32-clang-node-wasi":
        objects = []
        for name in ("case", "wasi"):
            obj = cell / (name + ".o")
            run(args.clang, "--target=wasm32-unknown-unknown", *WARN, "-ffreestanding", f"-O{level}",
                "-c", HERE / (name + ".c"), "-o", obj, host_libraries=args.clang_libraries)
            objects.append(obj)
        run(args.wasm_ld, "--no-entry", "--export=_initialize", "--export=perform",
            "--export=event_count", "--export=event_base", "--export-memory", *objects, "-o", artifact)
        assert artifact.read_bytes()[:8] == b"\0asm\x01\0\0\0"
        return artifact, {"module_format": "wasm32 version 1", "scope": "node-hosted-wasi-preview1"}
    target = "aarch64-linux-gnu" if profile.startswith("linux-aarch64") else "riscv64-linux-gnu"
    guest = next(row for row in tools["BASELINE"]["profiles"] if row["id"] == target)
    root = args.sysroots / target
    lib = root / "lib"
    objects = []
    for source in sources:
        obj = cell / (source.stem + ".o")
        run(args.clang, f"--target={target}", *guest["compiler_options"], "-isystem", root / "include",
            *WARN, f"-O{level}", "-c", source, "-o", obj, host_libraries=args.clang_libraries)
        objects.append(obj)
    loader = guest["dynamic_interpreter"]
    run(args.linker, "--no-undefined", "--dynamic-linker", loader, lib / "crt1.o", lib / "crti.o",
        *objects, lib / "libc.so.6", "--as-needed", root / loader[1:], lib / "crtn.o", "-o", artifact)
    assert machine(artifact) == guest["machine"]
    assert f"[Requesting program interpreter: {loader}]" in run(args.readelf, "-lW", artifact).stdout
    assert re.findall(r"\(NEEDED\).*\[([^]]+)\]", run(args.readelf, "-dW", artifact).stdout) == ["libc.so.6"]
    qemu = args.qemu_aarch64 if target.startswith("aarch64") else args.qemu_riscv64
    loaded = tools["loader_receipt"](qemu, root, artifact)
    runtime = {path: identity(root / path) for path in
               (loader[1:], loaded[1:], "lib/crt1.o", "lib/crti.o", "lib/crtn.o")}
    return artifact, {"machine": guest["machine"], "target": target, "interpreter": loader,
                      "scope": "qemu-linux-user-to-host-kernel", "runtime": runtime}


def syscall_view(stderr, target):
    """Keep the actual guest syscall lines on the two exact test descriptors."""
    slots, rows = {}, []
    for line in stderr.splitlines():
        call = re.fullmatch(r"\d+\s+(\w+)\((.*)\)\s+=\s+(-?\d+)(?:\s+errno=(\d+)\s+.*)?", line.strip())
        if not call:
            continue
        name, args, result, error = call.groups()
        if name in ("open", "openat") and f'"{target}"' in args:
            assert int(result) >= 0 and len(slots) < 2
            slots[int(result)] = len(slots)
            rows.append(["open", slots[int(result)], 0, 0])
            continue
        role = args.split(",", 1)[0]
        if role.isdecimal() and int(role) in slots and name in (
            "lseek", "pread64", "pwrite64", "read", "write", "close", "fcntl", "fcntl64"
        ):
            if name.startswith("fcntl"):
                assert "F_GETFD" in args
            rows.append([name.removesuffix("64"), slots[int(role)], int(result), int(error or 0)])
        if len(rows) >= 2 and sum(row[0] == "fcntl" for row in rows) == 2:
            break
    return rows


def observe(args, tools, cell, profile, binary, case, runtime, *, mutation=0, missing=False, trace=False):
    """Use fresh real files and run an ordinary loaded artifact, not an inspection substitute."""
    filename = cell / "payload.bin"
    filename.write_bytes(PLAN["initial_ascii"].encode("ascii"))
    arguments = (str(int(case["access"] == "read")), str(case["count"]), str(case["offset"]), str(mutation))
    if profile.startswith("wasm32"):
        argv = (args.node, "--no-warnings", HERE / "host.mjs", binary, filename, *arguments, str(int(missing)))
    elif runtime["scope"] == "qemu-linux-user-to-host-kernel":
        target = runtime["target"]
        qemu = args.qemu_aarch64 if target.startswith("aarch64") else args.qemu_riscv64
        argv = (qemu, "-L", args.sysroots / target, *(["-strace"] if trace else []), binary, filename, *arguments)
    else:
        argv = (binary, filename, *arguments)
    result = tools["command"](*argv)
    assert trace or not result.stderr, result.stderr
    observed = json.loads(result.stdout)
    observed["file"] = filename.read_bytes().hex()
    if trace:
        observed["guest_syscalls"] = syscall_view(result.stderr, filename)
    filename.unlink()
    return observed


def main():
    """Validate inherited input identities and replay all exact cases and controls."""
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("gcc", "clang", "clang-libraries", "linker", "wasm-ld", "node", "readelf",
                "qemu-aarch64", "qemu-riscv64", "sysroots"):
        p.add_argument(f"--{key}", type=lambda path: Path(path).absolute(), required=True)
    args = p.parse_args()
    tools = runpy.run_path(str(LINUX / "run.py"))
    identity, run = (tools[key] for key in ("file_identity", "command"))
    for name, wanted in PLAN["inputs"].items():
        assert identity(HERE.parent / name)["sha256"] == wanted, name
    native = json.loads((HOSTED / "evidence.json").read_bytes())["tools"]
    prior_guest = json.loads((LINUX / "evidence.json").read_bytes())
    previous = prior_guest["tools"]
    names = ("gcc", "clang", "linker", "wasm_ld", "node", "readelf", "qemu_aarch64", "qemu_riscv64")
    tool_receipts = {}
    for name in names:
        path = getattr(args, name)
        evidence = identity(path)
        origin = (native | previous)[name]
        assert evidence["sha256"] == origin["sha256"], (path, evidence, origin)
        evidence["version"] = run(path, "--version", host_libraries=args.clang_libraries if name == "clang" else None
                                  ).stdout.splitlines()[0]
        tool_receipts[name] = evidence
    library = identity(args.clang_libraries / "libclang-cpp.so.19.1")
    assert library == previous["clang_cpp"]
    tool_receipts["clang_cpp"] = library
    outcomes = []
    with TemporaryDirectory(prefix="rt13-positioned-files-") as temp:
        work = Path(temp)
        for profile in PLAN["targets"]:
            for level in PLAN["optimization"]:
                cell = work / f"{profile}-{level}"
                cell.mkdir()
                binary, facts = build(cell, profile, level, args, tools)
                is_guest = facts["scope"] == "qemu-linux-user-to-host-kernel"
                if is_guest:
                    pinned, = [row for row in prior_guest["profiles"]
                               if row["target"] == facts["target"] and row["level"] == level]
                    assert facts["runtime"] == pinned["runtime"]
                cases = {case["id"]: observe(args, tools, cell, profile, binary, case, facts,
                                             trace=is_guest and case["id"] == "replace-middle")
                         for case in PLAN["cases"]}
                ordinary = PLAN["cases"][0]
                mutations = {str(mode): observe(args, tools, cell, profile, binary, ordinary, facts,
                                                mutation=mode, trace=is_guest)
                             for mode in (1, 2)}
                missing = (observe(args, tools, cell, profile, binary, ordinary, facts, missing=True)
                           if profile.startswith("wasm32") else None)
                outcomes.append({"profile": profile, "optimization": level, "artifact": identity(binary),
                                 "runtime": facts, "cases": cases, "mutations": mutations,
                                 "missing_import": missing})
    result = {"protocol_sha256": identity(HERE / "protocol.json")["sha256"],
              "source": {name: identity(HERE / name) for name in ("case.h", "case.c", "linux.c", "wasi.c", "host.mjs")},
              "host": {"architecture": platform.machine(), "kernel": platform.release(), "python": platform.python_version()},
              "tools": tool_receipts, "lanes": outcomes}
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
