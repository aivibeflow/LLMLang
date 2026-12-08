"""Exercise LLMLang SPG dump framing through MCP import and native build."""

import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from mcp_e2e import server, shutdown_suite_daemons


PACKAGES = Path(__file__).resolve().parents[3] / "packages"
MAGIC = b"LLSPG\x0b\r\n"
MAX_RAW = 1 << 20
MAX_COMPRESSED = MAX_RAW + MAX_RAW // 255 + 16


def frame(payload, raw=1, *, compressed=None):
    length = len(payload) if compressed is None else compressed
    return struct.pack("<II", length, raw) + bytes(32) + payload


def run_case(artifact, name, data, status):
    result = subprocess.run([artifact], input=data, capture_output=True, timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (status, b"", b""), (name, result)


def check_framing(artifact, extra_dumps):
    real_dumps = [
        PACKAGES / "bootstrap_spg_framing" / "functions.dump",
        PACKAGES / "stdlib" / "functions.dump",
        *extra_dumps,
    ]
    for dump in real_dumps:
        run_case(artifact, dump.name, dump.read_bytes(), 0)

    # A 40-byte header starts at offset 4095, then an LZ4 block crosses
    # another 4096-byte read boundary. Payloads are opaque at this stage.
    split = MAGIC + frame(bytes(4047)) + frame(bytes(4096))
    valid = {
        "empty table": MAGIC,
        "header and payload across read boundaries": split,
        "maximum lengths": MAGIC + frame(bytes(MAX_COMPRESSED), MAX_RAW),
    }
    invalid = {
        "empty input": b"",
        "short magic": MAGIC[:-1],
        "wrong magic": MAGIC[:5] + b"\x0c" + MAGIC[6:],
        "short frame header": MAGIC + frame(b"")[:-1],
        "zero compressed length": MAGIC + frame(b""),
        "zero raw length": MAGIC + frame(b"x", 0),
        "oversized compressed length": MAGIC + frame(b"", compressed=MAX_COMPRESSED + 1),
        "oversized raw length": MAGIC + frame(b"x", MAX_RAW + 1),
        "maximum unsigned length field": MAGIC + frame(b"", compressed=0xFFFFFFFF),
        "truncated payload at read boundary": split[:-1],
        "trailing partial frame": split + b"x",
    }
    for name, data in valid.items():
        run_case(artifact, name, data, 0)
    for name, data in invalid.items():
        run_case(artifact, name, data, 1)

    directory = os.open(PACKAGES, os.O_RDONLY)
    try:
        failure = subprocess.run([artifact], stdin=directory, capture_output=True, timeout=10)
    finally:
        os.close(directory)
    assert (failure.returncode, failure.stdout, failure.stderr) == (2, b"", b""), failure


def main():
    executable = Path(sys.argv[1]).resolve(strict=True)
    extra_dumps = [Path(arg).resolve(strict=True) for arg in sys.argv[2:]]
    with tempfile.TemporaryDirectory() as directory:
        try:
            with server(executable, Path(directory) / "state") as client:
                for dependency in ("builtin", "syscalls", "stdlib"):
                    client.call("import_package", {"path": str(PACKAGES / dependency)})
                snapshot = client.call("import_package", {"path": str(PACKAGES / "bootstrap_spg_framing")})
                built = client.call("build_package", {
                    "snapshot_id": snapshot["snapshot_id"],
                    "target": "linux-x86_64",
                })
                check_framing(built["artifact"], extra_dumps)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_spg_framing_e2e: passed")


if __name__ == "__main__":
    main()
