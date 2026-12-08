"""Drive the native package-to-Rust path for one selected guard interface."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

from bootstrap_conformance import BootstrapError, input_files, native_artifact, require


PIN = re.compile(r"[0-9a-f]{64}")
PIN_REPLY = re.compile(rb"([0-9a-f]{64})\n([0-9a-f]{64})\n")
MAX_PROJECTION_INPUT = 1284


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


class Transport:
    def __init__(self):
        self.commands = []

    def call(self, stage: str, *args: str | Path, stdin: bytes = b"") -> bytes:
        command = [str(arg) for arg in args]
        try:
            result = subprocess.run(command, input=stdin, capture_output=True, timeout=30)
        except (OSError, subprocess.TimeoutExpired) as exc:
            raise BootstrapError(f"{stage}: could not complete native execution") from exc
        self.commands.append({
            "name": stage, "argv": command, "exit": result.returncode,
            "stdin_sha256": sha256(stdin), "stdout_sha256": sha256(result.stdout),
            "stderr_sha256": sha256(result.stderr),
        })
        if stage == "selected-fields" and (result.returncode, result.stdout, result.stderr) == (1, b"", b""):
            raise BootstrapError("FieldExportUnavailable: reader selected-fields rejected the request or is unavailable")
        require(not result.stderr and (not result.returncode or not result.stdout),
                f"{stage}: unexpected native subprocess output")
        require(result.returncode == 0, f"{stage}: exited with status {result.returncode}")
        return result.stdout


def select_fields(transport: Transport, reader: Path, package: Path, interface: str,
                  snapshot: str, signature: str, expected_fields: str | None,
                  limit: int) -> tuple[bytes, dict]:
    require(package.is_absolute() and package.is_dir(), "expected an absolute canonical package directory")
    require(PIN.fullmatch(snapshot) and PIN.fullmatch(signature), "expected lowercase SHA-256 pins")
    if expected_fields is not None:
        require(PIN.fullmatch(expected_fields), "expected a lowercase field SHA-256 pin")
    require(all(path.is_file() and not path.is_symlink() for path in package.iterdir()),
            "expected regular package files")
    with tempfile.TemporaryDirectory(prefix="llmlang-native-package-") as directory:
        private = Path(directory) / "package"
        shutil.copytree(package, private, symlinks=True)
        fingerprints = input_files(private)
        require(not transport.call("package", reader, "package", private),
                "package: expected silent native admission")
        require(not transport.call("snapshot", reader, "snapshot", private, snapshot),
                "snapshot: expected silent native snapshot verification")
        pins = PIN_REPLY.fullmatch(transport.call("resolve", reader, "resolve", private, interface))
        require(pins is not None, "resolve: expected exact implementation and contract pins")
        implementation, contract = (pin.decode("ascii") for pin in pins.groups())
        fields = transport.call("selected-fields", reader, "selected-fields", private, interface,
                                snapshot, implementation, contract, signature)
        require(0 < len(fields) <= limit, "selected-fields: invalid field stream size")
        if expected_fields is not None:
            require(sha256(fields) == expected_fields, "selected-fields: bytes differ from declared SHA-256")
        require(fingerprints == input_files(private), "package bytes changed during native admission")

    return fields, {
        "package": str(package),
        "interface": interface,
        "snapshot_id": snapshot,
        "implementation_pin": implementation,
        "contract_pin": contract,
        "signature_pin": signature,
        "package_files": fingerprints,
    }


def compile_guard(package: Path, interface: str, snapshot: str, signature: str,
                  reader: Path, kernel: Path, expected_fields: str | None,
                  launcher: Path | None = None) -> tuple[bytes, dict]:
    paths = {"reader": reader, "kernel": kernel}
    if launcher is not None:
        paths["launcher"] = launcher
    artifacts = {name: native_artifact(path) for name, path in paths.items()}
    if launcher is not None:
        require(artifacts["launcher"]["sha256"] != artifacts["kernel"]["sha256"],
                "launcher and native projector must be distinct artifacts")
    transport = Transport()

    fields, selection = select_fields(transport, reader, package, interface, snapshot, signature,
                                      expected_fields, MAX_PROJECTION_INPUT)
    lsx = transport.call("project-guard", kernel, "project-guard", selection["implementation_pin"],
                         selection["contract_pin"], signature, stdin=fields)
    require(lsx.startswith(b"LSX"), "project-guard: expected native LSX output")
    rust = transport.call("emit-rust", launcher or kernel, stdin=lsx)
    require(rust.strip(), "emit-rust: expected native Rust output")

    require(artifacts == {name: native_artifact(path) for name, path in paths.items()},
            "native executable changed during the run")
    receipt = {
        "scope": ("native-guard-saved-launch-package-to-rust" if launcher
                  else "native-guard-package-to-rust"),
        **selection,
        "artifacts": artifacts,
        "commands": transport.commands,
    }
    return rust, receipt


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reader", type=Path, required=True)
    parser.add_argument("--kernel", type=Path, required=True)
    parser.add_argument("--launcher", type=Path, help="distinct executable that emits Rust from projected LSX")
    parser.add_argument("--snapshot-id", required=True)
    parser.add_argument("--signature-pin", required=True)
    parser.add_argument("--fields-sha256", help="optional independent pin for the returned raw fields")
    parser.add_argument("--evidence", type=Path, help="new receipt path for a successful run")
    parser.add_argument("package", type=Path)
    parser.add_argument("interface")
    args = parser.parse_args()
    try:
        if args.evidence is not None:
            require(not args.evidence.exists(), "evidence path already exists")
        rust, receipt = compile_guard(
            args.package, args.interface, args.snapshot_id, args.signature_pin,
            args.reader.resolve(strict=True), args.kernel.resolve(strict=True), args.fields_sha256,
            args.launcher.resolve(strict=True) if args.launcher is not None else None,
        )
        if args.evidence is not None:
            with args.evidence.open("x", encoding="utf-8") as stream:
                json.dump(receipt, stream, indent=2, sort_keys=True)
                stream.write("\n")
    except (BootstrapError, OSError) as exc:
        print(exc, file=sys.stderr)
        return 1
    sys.stdout.buffer.write(rust)
    return 0


if __name__ == "__main__":
    sys.exit(main())
