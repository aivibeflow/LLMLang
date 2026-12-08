"""Transport native admission pins and canonical observer bytes to the native selector."""

import argparse
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


TABLES = ("functions", "function_signatures")
PIN_REPLY = re.compile(rb"([0-9a-f]{64})\n([0-9a-f]{64})\n")
MAX_FIELDS = 262144


class SelectionError(Exception):
    """The package or one of the native stages rejected the handoff."""


def invoke(stage: str, args: list, data: bytes = b"") -> bytes:
    try:
        result = subprocess.run(args, input=data, capture_output=True, timeout=30)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise SelectionError(f"{stage}: could not complete execution") from exc
    if result.stderr or (result.returncode and result.stdout):
        raise SelectionError(f"{stage}: unexpected subprocess output")
    if result.returncode:
        raise SelectionError(f"{stage}: exited with status {result.returncode}")
    return result.stdout


def select(package: Path, interface: str, reader: Path, observer: Path, selector: Path,
           expected: tuple[str, ...] = ()) -> bytes:
    if not package.is_absolute():
        raise SelectionError("PackageFailed: expected an absolute package directory")
    try:
        with tempfile.TemporaryDirectory(prefix="llmlang-selected-fields-") as temporary:
            # Give admission and both observer calls the same private package bytes.
            private = Path(temporary) / "package"
            if any(path.is_symlink() or not path.is_file() for path in package.iterdir()):
                raise SelectionError("PackageFailed: expected regular package files")
            shutil.copytree(package, private)
            if invoke("PackageFailed", [reader, "package", private]):
                raise SelectionError("PackageFailed: unexpected output on success")
            reply = invoke("BindingFailed", [reader, "resolve", private, interface, *expected])
            pins = PIN_REPLY.fullmatch(reply)
            if pins is None:
                raise SelectionError("BindingFailed: malformed implementation/contract pins")
            rows = []
            for table in TABLES:
                rows.append(invoke(
                    f"ObserverFailed: {table}",
                    [observer, table, private / f"{table}.index.json"],
                    (private / f"{table}.dump").read_bytes(),
                ))
            functions, signatures = rows
            if len(functions) + len(signatures) > MAX_FIELDS:
                raise SelectionError("ObserverFailed: canonical field streams exceed the selector limit")
            payload = len(functions).to_bytes(4, "little") + functions + signatures
            result = invoke("SelectorFailed",
                            [selector, *(pin.decode("ascii") for pin in pins.groups())], payload)
            if not result:
                raise SelectionError("SelectorFailed: did not emit canonical fields")
            return result
    except OSError as exc:
        raise SelectionError("PackageFailed: cannot read package files") from exc


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("reader", "observer", "selector"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--pins", nargs=2, default=(), metavar=("IMPLEMENTATION", "CONTRACT"))
    parser.add_argument("package", type=Path)
    parser.add_argument("interface")
    args = parser.parse_args()
    try:
        reader, observer, selector = (path.resolve(strict=True) for path in
                                      (args.reader, args.observer, args.selector))
        output = select(args.package, args.interface, reader, observer, selector, tuple(args.pins))
    except (SelectionError, OSError) as exc:
        print(exc, file=sys.stderr)
        return 1
    sys.stdout.buffer.write(output)
    return 0


if __name__ == "__main__":
    sys.exit(main())
