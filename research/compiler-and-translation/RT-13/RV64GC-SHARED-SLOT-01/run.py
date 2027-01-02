"""Replay the published slot handoff with linked RV64GC Linux pthreads."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import shlex
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parent / "SHARED-SLOT-ATOMIC-01"
ARM = HERE.parent / "AARCH64-SHARED-SLOT-01"
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
TOOLS = ("clang", "lld", "readelf", "llvm_objdump", "qemu")


def rv64_elf(path):
    """Check a little-endian RV64 ELF header with the expected double-float ABI."""
    with path.open("rb") as stream:
        header = stream.read(64)
    assert header[:6] == b"\x7fELF\x02\x01" and int.from_bytes(header[18:20], "little") == 243, path
    flags = int.from_bytes(header[48:52], "little")
    assert flags & 6 == 4, (path, flags)
    return flags


def target_flags(profile, architecture):
    """Select the exact frontend architecture and hard-float ABI."""
    return (f"--target={profile['triple']}", f"-march={architecture}", f"-mabi={profile['abi']}")


def include_identity(dependencies, sysroot, clang_headers, identity):
    """Record only exact headers consumed by these sources."""
    headers = {}
    for depfile in dependencies:
        paths = shlex.split(depfile.read_text().replace("\\\n", "").partition(":")[2])
        for path in map(Path, paths):
            if not path.is_absolute():
                path = (PREVIOUS / path).resolve()
            if path.is_relative_to(PREVIOUS):
                assert path.name in PROTOCOL["shared_slot_inputs_sha256"], path
                continue
            for name, root in (("glibc", sysroot / "include"), ("clang", clang_headers)):
                if path.is_relative_to(root):
                    headers[f"{name}/{path.relative_to(root)}"] = identity(path)
                    break
            else:
                raise AssertionError(f"unexpected include input {path}")
    return headers


def build(args, work, opt, oracle, helper, clang_headers):
    """Build from the pinned fixture and visibly pass its compiler IR into code emission."""
    command, identity = helper["command"], helper["identity"]
    profile = PROTOCOL["profile"]
    target = target_flags(profile, profile["architecture"])
    flags = (*target, f"-{opt}", *PROTOCOL["compiler_common"], "-isystem", args.sysroot / "include")
    ir, slot, native = (work / name for name in ("slot.ll", "slot.o", "native.o"))
    slot_deps, native_deps = (work / name for name in ("slot.d", "native.d"))
    command(args.clang, *flags, "-MD", "-MF", slot_deps, "-S", "-emit-llvm", "slot.c",
            "-o", ir, libraries=args.clang_libraries, cwd=PREVIOUS)
    ir_source = ir.read_text()
    assert 'target triple = "riscv64-unknown-linux-gnu"' in ir_source
    orders = oracle["inspect_ir"](ir_source)
    command(args.clang, *target, "-c", ir, "-o", slot, libraries=args.clang_libraries)
    command(args.clang, *flags, "-MD", "-MF", native_deps, "-c", "native.c", "-o", native,
            libraries=args.clang_libraries, cwd=PREVIOUS)
    headers = include_identity((slot_deps, native_deps), args.sysroot, clang_headers, identity)
    lib = args.sysroot / "lib"
    loader = profile["interpreter"]
    runtime = [lib / "crt1.o", lib / "crti.o", lib / "libc.so.6", args.sysroot / loader[1:], lib / "crtn.o"]
    start, init, libc, interpreter, end = runtime
    for path in (slot, native, *runtime):
        rv64_elf(path)
    artifact = work / "fixture.elf"
    command(args.lld, "--no-undefined", "--dynamic-linker", loader, start, init, slot, native, libc,
            "--as-needed", interpreter, end, "-o", artifact)
    elf_flags = rv64_elf(artifact)
    assert f"[Requesting program interpreter: {loader}]" in command(args.readelf, "-lW", artifact).stdout
    entries = command(args.readelf, "-dW", artifact).stdout
    assert re.findall(r"\(NEEDED\).*\[([^]]+)\]", entries) == ["libc.so.6"]
    tags = command(args.readelf, "-A", artifact).stdout
    isa, = re.findall(r"Tag_RISCV_arch:\s*\"([^\"]+)\"", tags)
    assert re.search(r"(?:^|_)a\d+p\d+(?:_|$)", isa) and not any(ext in isa for ext in ("zabha", "zacas"))
    return artifact, {"ir_input": identity(ir), "ir_atomic_operations": orders,
                      "elf_flags": elf_flags, "linked_isa_attribute": isa,
                      "header_inputs": headers,
                      "runtime_inputs": {str(path.relative_to(args.sysroot)): identity(path) for path in runtime}}


def inspect_linked(disassembly, oracle):
    """Locate the width-32 exclusive pair and the emitted ordering instructions."""
    assert not any(name in disassembly for name in ("__atomic_", "__sync_", "amocas"))
    result = {}
    for name in ("put", "take"):
        body = oracle["function_body"](disassembly, name)
        selected = re.findall(r"^\s*([a-f0-9]+):\s+[a-f0-9]+\s+(fence|lr\.w\.aq|sc\.w\.rl)\s+([^\n]+)",
                              body, re.MULTILINE)
        result[name] = [{"address": address, "instruction": instruction, "operands": operands.strip()}
                        for address, instruction, operands in selected]
    strand = {name: [f"{row['instruction']} {row['operands']}" if row["instruction"] == "fence"
                     else row["instruction"] for row in rows] for name, rows in result.items()}
    assert strand == {"put": ["fence r, rw", "fence rw, w"],
                      "take": ["fence r, rw", "lr.w.aq", "sc.w.rl", "fence rw, w"]}, strand
    return result


def no_a_guard(args, work, opt, command):
    """Compile the unchanged lock-free slot under an architecture without A."""
    negative = PROTOCOL["negative_profile"]
    obj = work / "no-a.o"
    process = command(args.clang, *target_flags(PROTOCOL["profile"], negative["architecture"]), f"-{opt}",
                      *PROTOCOL["compiler_common"], "-c", PREVIOUS / "slot.c", "-o", obj,
                      libraries=args.clang_libraries, checked=False)
    assert process.returncode != 0 and not obj.exists(), (process.returncode, process.stderr)
    marker = [line.partition("error: ")[2] for line in process.stderr.splitlines()
              if "error: " in line and negative["diagnostic"] in line]
    assert len(marker) == 1 and "static assertion" in marker[0], process.stderr
    return {"architecture": negative["architecture"], "exit": process.returncode,
            "diagnostic": marker[0], "object_emitted": obj.exists()}


def main():
    """Pin all inherited input, then emit exact RV64 guest observations and guards."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in (*TOOLS, "clang_libraries", "sysroot", "scratch"):
        parser.add_argument(f"--{name.replace('_', '-')}", required=True, type=lambda val: Path(val).absolute())
    args = parser.parse_args()
    for path, manifest in ((PREVIOUS, "shared_slot_inputs_sha256"), (ARM, "aarch64_inputs_sha256")):
        for name, digest in PROTOCOL[manifest].items():
            assert sha256((path / name).read_bytes()).hexdigest() == digest, name
    helper = runpy.run_path(str(ARM / "run.py"))
    oracle = runpy.run_path(str(PREVIOUS / "run.py"))
    command, identity = helper["command"], helper["identity"]
    previous = json.loads((PREVIOUS / "evidence.json").read_text())
    arm = json.loads((ARM / "evidence.json").read_text())
    clang_headers = Path(command(args.clang, "-print-resource-dir", libraries=args.clang_libraries).stdout.strip())
    cases = oracle["histories"]()
    assert cases == previous["reference"]
    commands = "".join("reset\n" + "\n".join(" ".join(map(str, step)) for step in case["commands"]) + "\n"
                       for case in cases.values())
    profile = PROTOCOL["profile"]
    qemu = [args.qemu, "-cpu", profile["qemu_cpu"], "-L", args.sysroot]
    observations = {}
    with TemporaryDirectory(prefix="rv64-slot-", dir=args.scratch) as directory:
        for opt in PROTOCOL["optimizations"]:
            work = Path(directory) / opt
            work.mkdir()
            artifact, inputs = build(args, work, opt, oracle, helper, clang_headers)
            disassembly = command(args.llvm_objdump, "-d", artifact).stdout
            linked = inspect_linked(disassembly, oracle)
            trace = command(*qemu, "-E", "LD_TRACE_LOADED_OBJECTS=1", artifact).stdout
            loaded, = re.findall(r"libc\.so\.6\s*=>\s*(/[^ ]+)\s*\(", trace)
            assert identity(args.sysroot / loaded[1:]) == inputs["runtime_inputs"]["lib/libc.so.6"], trace
            process = command(*qemu, artifact, inputs=commands, cwd=work)
            assert not process.stderr, process.stderr
            results = oracle["compare_effects"](process.stdout, cases)
            for earlier, lanes in ((previous, ("native", "wasm")), (arm, ("baseline", "lse"))):
                assert all(results == earlier["runs"][f"{lane}-{opt}"]["ordered_results"] for lane in lanes)
            observations[opt] = inputs | {"artifact": identity(artifact), "loader_resolved_libc": loaded,
                                          "linked_atomics": linked, "ordered_results": results,
                                          "no_a_compiler_guard": no_a_guard(args, work, opt, command)}
    tools = {}
    for name in TOOLS:
        path = getattr(args, name)
        libs = args.clang_libraries if name == "clang" else None
        tools[name] = identity(path) | {"version": command(path, "--version", libraries=libs).stdout.splitlines()[0]}
    tools["clang_cpp"] = identity(args.clang_libraries / "libclang-cpp.so.19.1")
    output = {"id": PROTOCOL["id"], "baseline": PROTOCOL["baseline"], "tools": tools,
              "profile": profile, "host": {"machine": platform.machine(), "system": platform.system(),
                                            "kernel": platform.release(), "python": platform.python_version()},
              "inputs": {name: identity(HERE / name) for name in ("protocol.json", "run.py")},
              "shared_slot_inputs_sha256": PROTOCOL["shared_slot_inputs_sha256"],
              "aarch64_archive_commit": "4e70cf996ef4598521c62f59b98af55f22967a6c",
              "aarch64_inputs_sha256": PROTOCOL["aarch64_inputs_sha256"], "runs": observations}
    print(json.dumps(output, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
