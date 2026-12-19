"""Build the archived freestanding SPG reader and check its framing behavior."""

import argparse
import os
from pathlib import Path
import subprocess
import tempfile

from stage0_kernel_e2e import FREESTANDING_PROFILE, PROFILE, emit, prepare_bundle, reject


def check_reader(stage0, reader, dump, linker, *, packages):
    data = dump.read_bytes()
    assert data.startswith(b"LLSPG\x0b\r\n") and len(data) > 8, "expected a nonempty canonical dump"
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        bundle = work / "bundle"
        index = prepare_bundle(bundle, reader, profile=FREESTANDING_PROFILE, packages=packages)

        first = emit(stage0, bundle, index)
        assert (first.returncode, first.stderr) == (0, b"") and first.stdout, (
            f"{reader}: expected freestanding Rust emission, got exit {first.returncode}"
            f" and {len(first.stdout)} stdout bytes\n{first.stderr.decode(errors='replace')}"
        )

        hosted = {**index, "profile": PROFILE}
        reject(stage0, bundle, hosted, b"Stage 0 requires a hosted executable")
        wrong_pin = [{**item} for item in index["dependencies"]]
        wrong_pin[1]["snapshot_id"] = "0" * 64
        reject(stage0, bundle, {**index, "dependencies": wrong_pin},
               b"bundle snapshot pin mismatch")

        second = emit(stage0, bundle, index)
        assert (second.returncode, second.stdout, second.stderr) == (0, first.stdout, b"")

        source = work / "reader.rs"
        source.write_bytes(first.stdout)
        executable = work / "reader"
        subprocess.run([
            os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target",
            "x86_64-unknown-linux-gnu", "--crate-type", "bin", "--crate-name", "llmlang_native",
            "-C", "target-cpu=x86-64", "-C", "debuginfo=2", "-C", "overflow-checks=yes",
            "-C", "panic=abort", "-C", "relocation-model=static", "-C", "link-arg=-nostartfiles",
            "-C", "link-arg=-static", "-C", f"linker={linker}", str(source), "-o", str(executable),
        ], check=True, timeout=120)
        elf = subprocess.run(
            ["readelf", "--program-headers", "--dynamic", "--wide", executable],
            check=True, capture_output=True, timeout=10,
        )
        assert b"INTERP" not in elf.stdout and b"(NEEDED)" not in elf.stdout, elf.stdout

        for input_bytes, status in ((data, 0), (data[:-1], 1)):
            result = subprocess.run([executable], input=input_bytes, capture_output=True, timeout=10)
            assert (result.returncode, result.stdout, result.stderr) == (status, b"", b""), result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage0", type=Path)
    parser.add_argument("reader_package", type=Path,
                        help="archived freestanding bootstrap_spg_framing package")
    parser.add_argument("--packages", type=Path,
                        help="dependency package directory (defaults to the reader's siblings)")
    parser.add_argument("--dump", type=Path)
    parser.add_argument("--linker", type=Path, required=True, help="absolute path of the pinned linker driver")
    args = parser.parse_args()
    reader = args.reader_package.resolve(strict=True)
    packages = args.packages.resolve(strict=True) if args.packages else reader.parent
    dump = args.dump or packages / "stdlib" / "functions.dump"
    check_reader(args.stage0.resolve(strict=True), reader,
                 dump.resolve(strict=True), args.linker.resolve(strict=True), packages=packages)
    print("stage0_spg_reader_e2e: passed (seed-built freestanding reader)")


if __name__ == "__main__":
    main()
