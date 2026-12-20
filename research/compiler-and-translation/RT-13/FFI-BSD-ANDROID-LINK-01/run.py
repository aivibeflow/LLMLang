"""Cross-link versioned BSD and Android artifacts without SDK or loader execution."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PORTABLE = HERE.parent / "FFI-LINUX-TRIPLE-REPLAY-01"
MATRIX = HERE.parent / "FFI-HOSTED-PROFILE-MATRIX-01" / "evidence.json"
PROFILES = ("freebsd", "openbsd", "netbsd", "android")
ARCHITECTURES = ("x86_64", "aarch64")
MACHINES = {"x86_64": "Advanced Micro Devices X86-64", "aarch64": "AArch64"}
NAME = "libtransition.so"
BASELINE = "9c586efc6a13677fc36407bbb0399c70306d12c3"


def invoke(*args, checked=True):
    """Run one pinned compiler, linker or inspection command."""
    result = subprocess.run(args, capture_output=True, text=True, timeout=20)
    if checked and result.returncode:
        raise RuntimeError(result.stderr)
    return result


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def field(text, label):
    return re.search(rf"(?m)^\s*{re.escape(label)}:\s*(\S[^\n]*)$", text)[1].strip()


def symbols(output, symbol):
    return {row.split()[6] for row in output.splitlines()
            if row.split() and row.split()[-1] == symbol}


def inspect(readelf, artifact, expected_machine):
    """Confirm the linked ELF type, exported/undefined symbols and closure."""
    header = invoke(readelf, "-hW", artifact).stdout
    dynamic = invoke(readelf, "-dW", artifact).stdout
    named = invoke(readelf, "--dyn-syms", "-W", artifact).stdout
    assert field(header, "Machine") == expected_machine
    assert "Shared object file" in field(header, "Type")
    assert field(header, "Class") == "ELF64"
    assert field(header, "Data") == "2's complement, little endian"
    return {
        "sha256": digest(artifact), "osabi": field(header, "OS/ABI"),
        "needed": re.findall(r"Shared library: \[([^\]]+)\]", dynamic),
        "soname": re.findall(r"Library soname: \[([^\]]+)\]", dynamic),
        "symbols": {symbol: sorted(symbols(named, symbol)) for symbol in ("transition", "run_transition")},
    }


def replay(args, directory, matrix):
    """Exercise static and shared dependency modes and preserve link refusals."""
    cells = {}
    objects = {}
    for name in PROFILES:
        for arch in ARCHITECTURES:
            label = f"{name}-{arch}"
            triple = matrix[label]["triple"]
            work = directory / label
            work.mkdir()
            opts = (f"--target={triple}", "-std=c17", "-ffreestanding", "-fno-builtin",
                    "-fPIC", "-O2", "-Wall", "-Wextra", "-Werror", "-I", PORTABLE)
            default = work / "default-client.o"
            default_compile = invoke(args.clang, *opts, "-fno-crash-diagnostics", "-c", HERE / "client.c",
                                     "-o", default, checked=False)
            for role, source, extra in (
                ("provider", PORTABLE / "provider.c", ()),
                ("alternate", PORTABLE / "provider.c", ("-DOMIT_COMMIT_EVENT",)),
                ("client", HERE / "client.c", ()),
            ):
                invoke(args.clang, *opts, "-fno-stack-protector", *extra, "-c", source, "-o", work / f"{role}.o")
            objects[label] = work
            archive = work / "libtransition.a"
            invoke(args.ar, "rcs", archive, work / "provider.o")
            assert invoke(args.ar, "t", archive).stdout.splitlines() == ["provider.o"]
            provider = work / NAME
            alternate = work / "alt-transition.so"
            invoke(args.linker, "-shared", "--no-undefined", "-soname", NAME, "-o", provider, work / "provider.o")
            invoke(args.linker, "-shared", "--no-undefined", "-soname", NAME, "-o", alternate, work / "alternate.o")
            client = work / "client.o"
            if default_compile.returncode:
                assert "frontend command failed" in default_compile.stderr, default_compile.stderr
                default_result = {"stage": "compile", "exit": default_compile.returncode,
                                  "diagnostic": "compiler frontend failed"}
            else:
                default_link = invoke(args.linker, "-shared", "--no-undefined", "-o", work / "default.so",
                                      default, archive, checked=False)
                missing = re.findall(r"undefined symbol: (\S+)", default_link.stderr)
                if default_link.returncode:
                    assert missing and all("stack_" in name for name in missing), default_link.stderr
                default_result = {"stage": "link", "exit": default_link.returncode, "missing": missing}
            linked = {}
            for route, dependencies in (("archive", (archive,)), ("shared", (provider,)), ("alternate", (alternate,))):
                output = work / f"{route}.so"
                invoke(args.linker, "-shared", "--no-undefined", "-o", output, client, *dependencies)
                linked[route] = inspect(args.readelf, output, MACHINES[arch])
            assert linked["archive"]["needed"] == []
            assert linked["archive"]["symbols"]["transition"] and "UND" not in linked["archive"]["symbols"]["transition"]
            assert linked["archive"]["symbols"]["run_transition"]
            for mode in ("shared", "alternate"):
                assert linked[mode]["needed"] == [NAME]
                assert linked[mode]["symbols"]["transition"] == ["UND"]
                assert linked[mode]["symbols"]["run_transition"]
            assert linked["shared"] == linked["alternate"]
            exact = inspect(args.readelf, provider, MACHINES[arch])
            changed = inspect(args.readelf, alternate, MACHINES[arch])
            assert exact["soname"] == changed["soname"] == [NAME]
            assert exact["sha256"] != changed["sha256"]
            refused = invoke(args.linker, "-shared", "--no-undefined", "-o", work / "missing.so",
                             client, checked=False)
            assert refused.returncode and "undefined symbol: transition" in refused.stderr
            cells[label] = {"triple": triple, "archive_sha256": digest(archive), "provider": exact,
                            "alternate_provider": changed, "links": linked, "missing_provider": "refused",
                            "compiler_default": default_result}
    for name in PROFILES:
        for arch, other in (ARCHITECTURES, ARCHITECTURES[::-1]):
            label = f"{name}-{arch}"
            work, foreign = objects[label], objects[f"{name}-{other}"]
            rejected = invoke(args.linker, "-shared", "--no-undefined", "-o", work / "wrong.so",
                              work / "client.o", foreign / "provider.o", checked=False)
            assert rejected.returncode and "incompatible" in rejected.stderr
            cells[label]["foreign_architecture"] = "refused"
    return cells


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("clang", "linker", "ar", "readelf"):
        parser.add_argument(f"--{name}", required=True, type=lambda p: Path(p).absolute())
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-ffi-elf-") as folder:
        cells = replay(args, Path(folder), json.loads(MATRIX.read_bytes())["profiles"])
    print(json.dumps({
        "schema": "llmlang-bsd-android-cross-link/1", "baseline": BASELINE,
        "tools": {name: {"version": invoke(getattr(args, name), "--version").stdout.splitlines()[0],
                         "sha256": digest(getattr(args, name))}
                  for name in ("clang", "linker", "ar", "readelf")},
        "sources": {path.name: digest(path) for path in (Path(__file__), HERE/"client.c",
                                                        PORTABLE/"provider.c", PORTABLE/"abi.h")},
        "matrix_sha256": digest(MATRIX), "profiles": cells,
    }, indent=2))


if __name__ == "__main__":
    main()
