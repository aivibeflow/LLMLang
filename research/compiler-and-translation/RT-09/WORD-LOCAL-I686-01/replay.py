"""Replay five emitted ADR-080 comparison leaves as bounded i686 artifacts."""

import argparse
import errno
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory


TARGET = "i686-unknown-linux-gnu"
RUSTC_VERSION = "rustc 1.85.1 (4eb161250 2025-03-15)"
RUSTC_COMMIT = "4eb161250e340c8f48f66e2b929ef4a5bed7c181"
PROFILE = {"abi": "linux-i686-sysv", "version": 1}
TEST = "target_word::leaf::tests::emit_checked_endpoint_cases"
INPUT_DIGEST = "a4afd242a5d46179d13a65fa0051d5b467130a7a3ec48be146fd698253be6465"
CASES = [("U64", 0), ("U64", 4294967295), ("I64", 0),
         ("I64", -2147483648), ("I64", 2147483647)]
ENTRY = """\
.text
.globl _start
_start:
  andl $-16, %esp
  call word_check
  movl %eax, %ebx
  movl $1, %eax
  int $0x80
.section .note.GNU-stack,"",@progbits
"""


def digest(data):
    return sha256(data).hexdigest()


def command(program, arguments, directory):
    return subprocess.run(
        [program, *arguments], cwd=directory, check=True, capture_output=True, timeout=45
    )


def check_rows(path):
    lines = path.read_text(encoding="utf-8").splitlines()
    assert f"test {TEST} ... ok" in lines or "ok" in lines
    assert any(line.startswith("test result: ok.") for line in lines)
    records = []
    for line in lines:
        prefix, separator, row = line.partition("WORD_LEAF ")
        if separator and prefix in ("", f"test {TEST} ... "):
            records.append(json.loads(row))
    assert len(records) == 16, "expected all emitted cases from the exact unit test"
    rows = [row for row in records if row["receipt"]["word"]["word_bits"] == 32]
    assert len(rows) == len(CASES)
    serialized = json.dumps(rows, sort_keys=True, separators=(",", ":")).encode("utf-8")
    assert digest(serialized) == INPUT_DIGEST, "changed exact selected receipt or emitted item"

    functions = []
    checks = []
    for index, ((kind, value), row) in enumerate(zip(CASES, rows)):
        letter = kind[0].lower()
        name = f"{kind[0]}Word"
        assert row["signature"] == f"() -> {kind}"
        assert row["input"] == f"{{ let word: {name} = {value}{letter}64 as {name}; return word as {kind}; }}"
        word_type = f"{letter}32"
        emitted_shape = f"fn word_leaf() -> {letter}64 {{ let b0: {word_type} = {value}{letter}64 as {word_type}; b0 as {letter}64 }}"
        assert row["rust"] == emitted_shape, "unexpected emitted primitive width or value"
        assert row["receipt"]["word"] == {
            "alignment_bytes": 4, "integer": name, "size_bytes": 4,
            "target_abi_profile": PROFILE, "word_bits": 32,
        }
        functions.append(row["rust"].replace("word_leaf(", f"word_leaf_{index}(", 1))
        checks.append(f"    if word_leaf_{index}() != {value}{letter}64 {{ return {index + 1}; }}")
    return "\n".join([
        "#![no_std]", *functions, '#[no_mangle]', 'pub extern "C" fn word_check() -> u32 {',
        "    if core::mem::size_of::<usize>() != 4 || core::mem::size_of::<u64>() != 8 { return 10; }",
        *checks, "    0", "}", "",
    ])


def load_emulator(directory):
    library = directory / "unicorn" / "lib" / "libunicorn.so.2"
    assert library.is_file()
    assert "unicorn" not in sys.modules
    os.environ["LIBUNICORN_PATH"] = str(library.parent)
    sys.path.insert(0, str(directory))
    import unicorn

    assert Path(unicorn.__file__).resolve().is_relative_to(directory)
    assert unicorn.__version__ == "2.1.2"
    assert unicorn.uc_version()[:2] == (2, 1)
    return unicorn, {
        "version": unicorn.__version__, "core_api": list(unicorn.uc_version()),
        "shared_library_sha256": digest(library.read_bytes()),
    }


def segments(elf):
    assert elf[:7] == b"\x7fELF\x01\x01\x01"
    assert struct.unpack_from("<HH", elf, 16) == (2, 3), "expected an i386 ELF32 executable"
    entry, headers = struct.unpack_from("<II", elf, 24)
    stride, count = struct.unpack_from("<HH", elf, 42)
    assert stride == 32 and 0 < count <= 16 and headers + count * stride <= len(elf)
    loads = []
    for index in range(count):
        kind, offset, address, _, filesz, memsz, flags, _ = struct.unpack_from(
            "<8I", elf, headers + index * stride
        )
        assert kind not in (2, 3), "expected a static executable without a dynamic loader"
        if kind == 1 and memsz:
            assert filesz <= memsz and offset + filesz <= len(elf)
            loads.append((address, memsz, flags, elf[offset:offset + filesz]))
    assert any(flags & 1 and start <= entry < start + size for start, size, flags, _ in loads)
    return entry, loads


def emulate(unicorn, entry, loads):
    from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EBX, UC_X86_REG_ESP

    machine = unicorn.Uc(unicorn.UC_ARCH_X86, unicorn.UC_MODE_32)
    for address, size, flags, payload in loads:
        start = address & ~4095
        end = (address + size + 4095) & ~4095
        machine.mem_map(start, end - start)
        machine.mem_write(address, payload)
        protection = ((flags & 4) >> 2) | (flags & 2) | ((flags & 1) << 2)
        machine.mem_protect(start, end - start, protection)

    stack = 0x7FF00000
    machine.mem_map(stack, 0x10000, unicorn.UC_PROT_READ | unicorn.UC_PROT_WRITE)
    machine.reg_write(UC_X86_REG_ESP, stack + 0xFFF0)
    exit_codes = []

    def on_interrupt(cpu, interrupt, _):
        assert interrupt == 0x80 and cpu.reg_read(UC_X86_REG_EAX) == 1
        exit_codes.append(cpu.reg_read(UC_X86_REG_EBX))
        cpu.emu_stop()

    machine.hook_add(unicorn.UC_HOOK_INTR, on_interrupt)
    machine.emu_start(entry, 0, timeout=1_000_000, count=20_000)
    assert exit_codes == [0], f"unexpected guest exit observation: {exit_codes}"
    return {"mode": "emulated_i686", "exit_code": 0}


def observe(args, directory):
    source = check_rows(args.unit_test_log)
    unicorn, emulator = load_emulator(args.unicorn_dir)
    version = command(args.rustc, ["-vV"], directory).stdout.decode("utf-8").strip()
    assert version.splitlines()[0] == RUSTC_VERSION
    assert f"commit-hash: {RUSTC_COMMIT}" in version.splitlines()
    libdir = command(args.rustc, ["--print", "target-libdir", "--target", TARGET], directory)
    core, = Path(libdir.stdout.decode("utf-8").strip()).glob("libcore-*.rlib")

    (directory / "witness.rs").write_text(source, encoding="utf-8")
    (directory / "entry.S").write_text(ENTRY, encoding="utf-8")
    assemble = ["--32", "entry.S", "-o", "entry.o"]
    command(args.assembler, assemble, directory)
    profiles = {}
    for level in (0, 3):
        elf_name = f"witness-o{level}"
        object_name = f"{elf_name}.o"
        compile_rust = [
            "--edition=2021", "--crate-type=lib", "--emit=obj", f"--target={TARGET}",
            "-C", "panic=abort", "-C", "relocation-model=static", "-C", f"opt-level={level}",
            "witness.rs", "-o", object_name,
        ]
        link = ["-m", "elf_i386", "-static", "-o", elf_name, "entry.o", object_name]
        command(args.rustc, compile_rust, directory)
        command(args.linker, link, directory)
        elf = (directory / elf_name).read_bytes()
        entry, loads = segments(elf)

        try:
            result = command(directory / elf_name, [], directory)
            assert not result.stdout and not result.stderr
            native = {"status": "returned", "exit_code": result.returncode}
        except OSError as error:
            if error.errno != errno.ENOEXEC:
                raise
            native = {"status": "refused", "errno": "ENOEXEC"}

        profiles[f"O{level}"] = {
            "compile": ["rustc", *compile_rust], "link": ["ld", *link],
            "elf32_sha256": digest(elf), "host_execution": native,
            "guest_execution": emulate(unicorn, entry, loads),
        }

    def tool_version(program):
        return command(program, ["--version"], directory).stdout.decode("utf-8").splitlines()[0]

    return {
        "schema": "llmlang-word-i686-detached-observation/v1",
        "target": TARGET, "abi_profile": PROFILE, "word_bits": 32, "cases": CASES,
        "input_receipts_sha256": INPUT_DIGEST, "witness_sha256": digest(source.encode("utf-8")),
        "entry_sha256": digest(ENTRY.encode("utf-8")),
        "host": {"os": platform.system(), "architecture": platform.machine()},
        "rustc": {
            "version": version, "executable_sha256": digest(args.rustc.read_bytes()),
            "target_core_sha256": digest(core.read_bytes()),
        },
        "assembler": tool_version(args.assembler), "linker": tool_version(args.linker),
        "emulator": emulator, "assemble": ["as", *assemble], "profiles": profiles,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("unit-test-log", "rustc", "unicorn-dir", "assembler", "linker"):
        parser.add_argument(f"--{option}", required=True, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the comparison requires Python assertions")
    for key, value in vars(args).items():
        setattr(args, key, value.resolve(strict=True))
    with TemporaryDirectory(prefix="word-i686-") as work:
        results = observe(args, Path(work))
    print(json.dumps(results, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
