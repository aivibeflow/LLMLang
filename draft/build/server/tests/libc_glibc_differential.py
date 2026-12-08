"""Compare selected descriptor calls against glibc with separately linked C clients."""

import argparse
from difflib import unified_diff
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import server, shutdown_suite_daemons
from libc_fixtures import load_libc
import run_timing


SOURCE = Path(__file__).with_name("fixtures") / "libc_glibc_descriptor_trace.c"
GLIBC_SYMBOLS = {"openat64", "pread64", "close"}
LLMLANG_SYMBOLS = {"llmlang_c_openat", "llmlang_c_pread", "llmlang_c_close"}


def run_client(root, name, level, extra):
    run_directory = root / name
    run_directory.mkdir()
    binary = run_directory / "descriptor_trace"
    with run_timing.step("compiler", f"descriptor differential {name} O{level}"):
        subprocess.run([
            "cc", "-std=c17", "-D_POSIX_C_SOURCE=200809L", "-D_FILE_OFFSET_BITS=64",
            "-Wall", "-Wextra", "-Werror", f"-O{level}", SOURCE, *extra, "-o", binary,
        ], check=True, timeout=30)
    dynamic_symbols = subprocess.check_output(["readelf", "--dyn-syms", "--wide", binary], text=True, timeout=10)
    imports = set(re.findall(r"\bUND\s+(\w+(?:@[\w.]+)?)", dynamic_symbols))
    with run_timing.step("process", f"descriptor differential {name} O{level}"):
        trace = subprocess.check_output([binary], cwd=run_directory, text=True, timeout=10)
    return imports, trace


def check_descriptor_differential(executable, root, glibc_version):
    with server(executable, root) as client:
        libc = load_libc(client.call, key="libc-glibc-differential")["libc"]
        for level in (0, 3):
            imports, reference = run_client(root, f"glibc-O{level}", level, [])
            assert reference.splitlines()[0] == f"glibc {glibc_version}", reference
            versioned = {name for name in imports if name.partition("@GLIBC_")[0] in GLIBC_SYMBOLS}
            assert {name.split("@")[0] for name in versioned} == GLIBC_SYMBOLS, imports
            assert all("@GLIBC_" in name for name in versioned), imports

            build = client.call("build_package", {
                "snapshot_id": libc["snapshot_id"], "target": "linux-x86_64",
                "artifact_kind": "c_shared", "optimize": level == 3,
            })
            imports, actual = run_client(root, f"llmlang-O{level}", level, [
                "-DUSE_LLMLANG", "-include", build["header"], build["artifact"],
            ])
            assert LLMLANG_SYMBOLS <= imports, imports
            assert not any(name.startswith(("openat64@", "pread64@")) for name in imports), imports
            if actual != reference:
                diff = "".join(unified_diff(reference.splitlines(keepends=True), actual.splitlines(keepends=True),
                                            fromfile="glibc", tofile="LLMLang"))
                raise AssertionError(f"Descriptor trace differs at O{level}\n{diff}")
            print(f"O{level} matched glibc {glibc_version} ({', '.join(sorted(versioned))})")
            print(reference, end="")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--glibc-version", default="2.41", help="required runtime release (default: %(default)s)")
    args = parser.parse_args()
    with run_timing.run("libc-glibc-differential"), TemporaryDirectory(prefix="llmlang-glibc-diff-") as directory:
        try:
            run_timing.scenario(check_descriptor_differential, args.executable.resolve(), Path(directory),
                                args.glibc_version)
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()
