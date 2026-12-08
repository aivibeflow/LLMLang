"""Replay one pinned SPG interface through the typed reader and LS1 kernel."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile


FIXTURE = Path(__file__).resolve().with_name("replay")
TABLES = ("functions", "function_signatures")
TABLE_FILES = {f"{table}.{suffix}" for table in TABLES for suffix in ("dump", "index.json")}
PACKAGE_MISMATCH = "UnsupportedProfile: package bytes differ from the pinned replay fixture"


class ReplayError(Exception):
    """A package, fixture, or child process violated the replay contract."""


def read_package(package: Path, pins: dict[str, str]) -> dict[str, bytes]:
    if not package.is_absolute():
        raise ReplayError("InputError: expected one absolute SPG package directory")
    try:
        files = {path.name: path for path in package.iterdir()}
        if files.keys() != pins.keys():
            raise ReplayError(PACKAGE_MISMATCH)
        tables = {}
        for name, path in sorted(files.items()):
            if path.is_symlink() or not path.is_file():
                raise ReplayError(PACKAGE_MISMATCH)
            data = path.read_bytes()
            if hashlib.sha256(data).hexdigest() != pins[name]:
                raise ReplayError(PACKAGE_MISMATCH)
            if name in TABLE_FILES:
                tables[name] = data
        return tables
    except OSError as exc:
        raise ReplayError("InputError: cannot read SPG package directory") from exc


def invoke(role: str, argv: list[Path | str], data: bytes, *, silent: bool) -> bytes:
    try:
        result = subprocess.run(argv, input=data, capture_output=True, timeout=30)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise ReplayError(f"{role}: could not complete execution") from exc
    if result.stderr or (silent and result.stdout) or (result.returncode and result.stdout):
        raise ReplayError(f"{role}: unexpected output")
    if result.returncode:
        raise ReplayError(f"{role}: exited with status {result.returncode}")
    if not silent and not result.stdout.strip():
        raise ReplayError(f"{role}: did not emit Rust")
    return result.stdout


def replay(package: Path, reader: Path, kernel: Path) -> bytes:
    pins = json.loads((FIXTURE / "pins.json").read_text(encoding="utf-8"))
    tables = read_package(package, pins["package_files"])
    ls1 = (FIXTURE / "compute.ls1").read_bytes()
    if hashlib.sha256(ls1).hexdigest() != pins["ls1_sha256"]:
        raise ReplayError("FixtureError: LS1 bytes differ from the pinned representation")
    with tempfile.TemporaryDirectory(prefix="llmlang-package-replay-") as directory:
        for table in TABLES:
            index = Path(directory) / f"{table}.index.json"
            index.write_bytes(tables[index.name])
            invoke(f"ReaderFailed: {table}", [reader, table, index], tables[f"{table}.dump"],
                   silent=True)
    return invoke("KernelFailed", [kernel], ls1, silent=False)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reader", type=Path, required=True, help="generated typed SPG reader")
    parser.add_argument("--kernel", type=Path, required=True, help="generated LS1 kernel")
    parser.add_argument("package", type=Path, help="absolute path to the pinned SPG package")
    args = parser.parse_args()
    try:
        result = replay(args.package, args.reader.resolve(strict=True), args.kernel.resolve(strict=True))
    except ReplayError as exc:
        print(exc, file=sys.stderr)
        return 1
    except (OSError, ValueError, KeyError):
        print("SetupError: cannot prepare replay inputs or executables", file=sys.stderr)
        return 1
    sys.stdout.buffer.write(result)
    return 0


if __name__ == "__main__":
    sys.exit(main())
