"""Replay the published shared-slot fixture on explicitly selected AArch64 QEMU CPUs."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
import re
import resource
import runpy
import shlex
import signal
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PREVIOUS = HERE.parent / "SHARED-SLOT-ATOMIC-01"
TOOLS = ("clang", "lld", "readelf", "llvm_objdump", "qemu")


def identity(path):
    """Hash a file in place without copying cached tools or sysroot inputs."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def command(*argv, inputs=None, libraries=None, cwd=None, checked=True):
    """Run a bounded subprocess with explicit loader and QEMU environment."""
    env = {key: value for key, value in os.environ.items()
           if not key.startswith(("LD_", "QEMU_")) and key != "GLIBC_TUNABLES"}
    env["LC_ALL"] = "C"
    if libraries is not None:
        env["LD_LIBRARY_PATH"] = str(libraries)
    return subprocess.run(argv, input=inputs, text=True, capture_output=True, cwd=cwd,
                          env=env, check=checked, timeout=30)


def aarch64_elf(path):
    """Validate the little-endian AArch64 ELF machine identifier."""
    with path.open("rb") as stream:
        header = stream.read(20)
    assert header[:6] == b"\x7fELF\x02\x01" and int.from_bytes(header[18:20], "little") == 183, path


def build(args, work, arch, optimization, clang_headers):
    """Compile the archived slot and harness and explicitly link pinned guest libc."""
    headers = {}
    objects = []
    root = args.sysroot
    for source_name in ("slot.c", "native.c"):
        source = PREVIOUS / source_name
        obj = work / source.with_suffix(".o").name
        deps = obj.with_suffix(".d")
        command(args.clang, f"--target={PROTOCOL['target']}", f"-march={arch}", f"-{optimization}",
                *PROTOCOL["compiler_common"], "-isystem", root / "include", "-MD", "-MF", deps,
                "-c", source, "-o", obj, libraries=args.clang_libraries)
        dependencies = shlex.split(deps.read_text().replace("\\\n", "").partition(":")[2])
        for path in map(Path, dependencies):
            if path.is_relative_to(PREVIOUS):
                assert path.name in PROTOCOL["unchanged_shared_slot_inputs_sha256"], path
                continue
            for name, prefix in (("glibc", root / "include"), ("clang", clang_headers)):
                if path.is_relative_to(prefix):
                    headers[f"{name}/{path.relative_to(prefix)}"] = identity(path)
                    break
            else:
                raise AssertionError(f"unexpected include input {path}")
        aarch64_elf(obj)
        objects.append(obj)
    lib = root / "lib"
    loader = PROTOCOL["interpreter"]
    runtime = [lib / "crt1.o", lib / "crti.o", lib / "libc.so.6", root / loader[1:], lib / "crtn.o"]
    for path in runtime:
        aarch64_elf(path)
    artifact = work / "fixture.elf"
    start, init, libc, interpreter, end = runtime
    command(args.lld, "--no-undefined", "--dynamic-linker", loader, start, init, *objects, libc,
            "--as-needed", interpreter, end, "-o", artifact)
    aarch64_elf(artifact)
    assert f"[Requesting program interpreter: {loader}]" in command(args.readelf, "-lW", artifact).stdout
    entries = command(args.readelf, "-dW", artifact).stdout
    assert re.findall(r"\(NEEDED\).*\[([^]]+)\]", entries) == ["libc.so.6"]
    return artifact, headers, {str(path.relative_to(root)): identity(path) for path in runtime}


def inspect_linked(args, artifact, oracle, lse):
    """Locate the actual 32-bit operations in the linked put and take code."""
    disassembly = command(args.llvm_objdump, "-d", artifact).stdout
    assert "__aarch64_cas" not in disassembly and "__atomic_" not in disassembly
    instructions = {}
    for name in ("put", "take"):
        body = oracle["function_body"](disassembly, name)
        atomics = re.findall(r"^\s*([a-f0-9]+):\s+[a-f0-9]+\s+(ldar|stlr|ldaxr|stlxr|casal)\s+([^\n]+)", body, re.MULTILINE)
        assert atomics and all(re.match(r"w(?:[0-9]+|zr)(?:,|\s)", operands) for _, _, operands in atomics), (name, body)
        instructions[name] = [{"address": addr, "instruction": mnemonic, "operands": operands.strip()}
                              for addr, mnemonic, operands in atomics]
    expected_take = ["ldar", "casal", "stlr"] if lse else ["ldar", "ldaxr", "stlxr", "stlr"]
    assert [row["instruction"] for row in instructions["put"]] == ["ldar", "stlr"]
    assert [row["instruction"] for row in instructions["take"]] == expected_take
    return instructions


def cpu_guard(args, artifact, work, instructions, lse):
    """Try the same ordinary handoff on the baseline emulated CPU without producing a core."""
    case = PROTOCOL["fixture"]
    options = ["-strace"] if lse else []
    completed = command(args.qemu, "-cpu", PROTOCOL["profiles"]["baseline"]["qemu_cpu"], *options,
                        "-L", args.sysroot, artifact, inputs="\n".join(case["guard_input"]) + "\n",
                        cwd=work, checked=False)
    if not lse:
        assert completed.returncode == 0 and completed.stdout.splitlines() == case["guard_success"]
        return {"status": "ordinary take completed", "stdout": completed.stdout.splitlines()}
    assert completed.returncode == -signal.SIGILL, (completed.returncode, completed.stderr, completed.stdout)
    cas, = [int(row["address"], 16) for row in instructions["take"] if row["instruction"] == "casal"]
    signal_lines = [line for line in completed.stderr.splitlines() if "si_signo=SIGILL" in line]
    addresses = [int(match, 16) for match in re.findall(r"\bsi_addr=0x([0-9a-f]+)", "\n".join(signal_lines), re.I)]
    assert cas in addresses, (hex(cas), completed.stderr[-4000:])
    return {"status": "SIGILL", "linked_cas_address": hex(cas), "guest_signal_address": hex(cas),
            "guest_trace_signal": "si_signo=SIGILL"}


def replay(args, work, oracle, previous, clang_headers):
    """Compare actual AArch64 ordered traces with the same queue and prior receipts."""
    cases = oracle["histories"]()
    assert cases == previous["reference"]
    commands = "".join("reset\n" + "\n".join(" ".join(map(str, step)) for step in case["commands"]) + "\n"
                       for case in cases.values())
    results = {}
    for profile, target in PROTOCOL["profiles"].items():
        cpu = target["qemu_cpu"]
        for opt in PROTOCOL["optimizations"]:
            label = f"{profile}-{opt}"
            directory = work / label
            directory.mkdir()
            elf, headers, runtime = build(args, directory, target["architecture"], opt, clang_headers)
            linked = inspect_linked(args, elf, oracle, profile == "lse")
            qemu = [args.qemu, "-cpu", cpu, "-L", args.sysroot]
            trace = command(*qemu, "-E", "LD_TRACE_LOADED_OBJECTS=1", elf).stdout
            found, = re.findall(r"libc\.so\.6\s*=>\s*(/[^ ]+)\s*\(", trace)
            assert identity(args.sysroot / found[1:]) == runtime["lib/libc.so.6"], trace
            process = command(*qemu, elf, inputs=commands, cwd=directory)
            assert not process.stderr, process.stderr
            observed = oracle["compare_effects"](process.stdout, cases)
            assert all(observed == previous["runs"][f"{lane}-{opt}"]["ordered_results"]
                       for lane in ("native", "wasm"))
            feature = cpu_guard(args, elf, directory, linked, profile == "lse")
            results[label] = {"architecture": target["architecture"], "cpu": cpu, "machine": 183,
                              "interpreter": PROTOCOL["interpreter"], "resolved_libc": found,
                              "header_inputs": headers, "runtime_inputs": runtime, "artifact": identity(elf),
                              "linked_atomics": linked, "ordered_results": observed, "cortex_a53_guard": feature}
    return results


def main():
    """Pin inputs and emit one structured receipt for isolated seed replay."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in (*TOOLS, "clang_libraries", "sysroot", "scratch"):
        parser.add_argument(f"--{name.replace('_', '-')}", required=True, type=lambda value: Path(value).absolute())
    args = parser.parse_args()
    for name, digest in PROTOCOL["unchanged_shared_slot_inputs_sha256"].items():
        assert identity(PREVIOUS / name)["sha256"] == digest, name
    tools = {}
    for name in TOOLS:
        path = getattr(args, name)
        libs = args.clang_libraries if name == "clang" else None
        tools[name] = identity(path) | {"version": command(path, "--version", libraries=libs).stdout.splitlines()[0]}
    tools["clang_cpp"] = identity(args.clang_libraries / "libclang-cpp.so.19.1")
    clang_headers = Path(command(args.clang, "-print-resource-dir", libraries=args.clang_libraries).stdout.strip())
    oracle = runpy.run_path(str(PREVIOUS / "run.py"))
    previous = json.loads((PREVIOUS / "evidence.json").read_text())
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    with TemporaryDirectory(prefix="aarch64-slot-", dir=args.scratch) as directory:
        results = replay(args, Path(directory), oracle, previous, clang_headers)
    assert len(results) == 4
    summary = {"baseline": PROTOCOL["baseline"], "id": PROTOCOL["id"], "tools": tools,
               "host": {"machine": platform.machine(), "system": platform.system(), "kernel": platform.release(),
                        "python": platform.python_version()},
               "file_pins": {name: identity(HERE / name) for name in ("protocol.json", "run.py")},
               "prior_pins": PROTOCOL["unchanged_shared_slot_inputs_sha256"], "runs": results}
    print(json.dumps(summary, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
