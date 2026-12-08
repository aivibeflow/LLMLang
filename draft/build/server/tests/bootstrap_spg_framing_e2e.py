"""Exercise LLMLang SPG framing and decoding through native MCP builds."""

import ctypes
from ctypes.util import find_library
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from mcp_e2e import local, server, shutdown_suite_daemons


PACKAGES = Path(__file__).resolve().parents[3] / "packages"
MAGIC = b"LLSPG\x0b\r\n"
MAX_RAW = 1 << 20
MAX_COMPRESSED = MAX_RAW + MAX_RAW // 255 + 16
PACKAGE = PACKAGES / "bootstrap_spg_framing"


def frame(payload, raw=1, *, compressed=None):
    length = len(payload) if compressed is None else compressed
    return struct.pack("<II", length, raw) + bytes(32) + payload


def literal(data):
    length = len(data)
    if length < 15:
        return bytes((length << 4,)) + data
    blocks, tail = divmod(length - 15, 255)
    return b"\xf0" + b"\xff" * blocks + bytes((tail,)) + data


def run_case(artifact, name, data, status, stdout=b""):
    result = subprocess.run([artifact], input=data, capture_output=True, timeout=10)
    assert (result.returncode, result.stderr) == (status, b""), (name, result)
    assert result.stdout == stdout, (name, len(result.stdout), len(stdout))


def fixtures(extra_dumps):
    # The second header starts at offset 4095 and its payload spans another read.
    split = MAGIC + frame(literal(b"a" * 4030), 4030) + frame(literal(b"b" * 4096), 4096)
    valid = {
        "empty table": MAGIC,
        "literal-only block": MAGIC + frame(literal(b"hello"), 5),
        "overlapping match with extended length": MAGIC + frame(b"\x1fa\x01\x00\xff\x00\x50world", 280),
        "header and payload across read boundaries": split,
        "maximum decoded length": MAGIC + frame(literal(bytes(MAX_RAW)), MAX_RAW),
    }
    for dump in (PACKAGE / "functions.dump", PACKAGES / "stdlib" / "functions.dump", *extra_dumps):
        valid[str(dump)] = dump.read_bytes()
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
        "truncated literal extension": MAGIC + frame(b"\xf0\xff", 300),
        "truncated literal run": MAGIC + frame(b"\x50ab", 5),
        "truncated match offset": MAGIC + frame(b"\x10a\x01", 24),
        "truncated match extension": MAGIC + frame(b"\x1fa\x01\x00\xff", 300),
        "zero match offset": MAGIC + frame(b"\x1fa\x00\x00\xff\x00\x50world", 280),
        "match before first output": MAGIC + frame(b"\x1fa\x02\x00\xff\x00\x50world", 280),
        "decoded size mismatch": MAGIC + frame(literal(b"hi"), 3),
        "match exceeds output capacity": MAGIC + frame(b"\x1fa\x01\x00\xff\x00\x50world", 25),
        "short final literal run after match": MAGIC + frame(b"\x18a\x01\x00\x40tail", 17),
    }
    return valid, invalid


def check_framing(artifact, extra_dumps):
    valid, invalid = fixtures(extra_dumps)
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


def make_byte_observer(client, snapshot):
    # Publish only in the isolated MCP test workspace. Use the checked-in
    # entry and the same exact decoder pin, exposing completed records there.
    binding, = json.loads((PACKAGE / "bindings.json").read_text(encoding="utf-8"))
    functions = json.loads((PACKAGE / "functions.json").read_text(encoding="utf-8"))
    entry = next(row for row in functions if row["implHash"] == binding["implHash"])
    body = entry["canonicalBody"]
    anchor = "payload_used = 0 ;"
    assert body.count(anchor) == 1, body
    body = body.replace(anchor, """
        let mut stdout = match stdlib::io::stdout() {
            Ok(file) => file,
            Err(_) => return 2,
        };
        match stdlib::io::write_all(&mut stdout, &raw[..raw_length]) {
            Ok(()) => (),
            Err(_) => return 2,
        }
    """ + anchor)
    workspace = client.call("open_workspace", {"snapshot_id": snapshot["snapshot_id"]})
    state = {"workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"]}
    observed = client.call("apply_change_set", {
        **state,
        "idempotency_key": "observe-decoded-bytes",
        "operations": [
            {"op": "set_version", "version": "lz4-byte-observer", "expected_version": snapshot["version"]},
            {"op": "put_function", "id": "observe", "signature": "() -> ExitStatus",
             "canonical_body": body, "provided_contract": entry["providedContractHash"],
             "arch": binding["arch"], "os": binding["os"]},
            {"op": "bind", "interface": binding["interfaceHash"], "implementation": local("observe"),
             "expected_implementation": binding["implHash"], "arch": binding["arch"], "os": binding["os"]},
        ],
    })
    published = client.call("commit_workspace", {**state, "expected_revision": observed["revision"]})
    return client.call("build_package", {
        "snapshot_id": published["snapshot_id"],
        "target": "linux-x86_64",
    })["artifact"]


def independent_decoder():
    library = find_library("lz4")
    assert library, "liblz4 is required for the independent byte oracle"
    decode = ctypes.CDLL(library).LZ4_decompress_safe
    decode.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_int, ctypes.c_int]
    decode.restype = ctypes.c_int

    def raw_records(dump):
        output = bytearray()
        offset = len(MAGIC)
        while offset < len(dump):
            compressed, raw = struct.unpack_from("<II", dump, offset)
            offset += 40
            record = ctypes.create_string_buffer(raw)
            assert decode(dump[offset:offset + compressed], record, compressed, raw) == raw
            output.extend(record.raw)
            offset += compressed
        assert offset == len(dump)
        return bytes(output)

    return raw_records


def main():
    executable = Path(sys.argv[1]).resolve(strict=True)
    extra_dumps = [Path(arg).resolve(strict=True) for arg in sys.argv[2:]]
    with tempfile.TemporaryDirectory() as directory:
        try:
            with server(executable, Path(directory) / "state") as client:
                for dependency in ("builtin", "syscalls", "stdlib"):
                    client.call("import_package", {"path": str(PACKAGES / dependency)})
                snapshot = client.call("import_package", {"path": str(PACKAGE)})
                built = client.call("build_package", {
                    "snapshot_id": snapshot["snapshot_id"],
                    "target": "linux-x86_64",
                })
                check_framing(built["artifact"], extra_dumps)
                observer = make_byte_observer(client, snapshot)
                raw_records = independent_decoder()
                valid, _ = fixtures(extra_dumps)
                for name, dump in valid.items():
                    run_case(observer, name, dump, 0, raw_records(dump))
        finally:
            shutdown_suite_daemons()
    print("bootstrap_spg_framing_e2e: passed")


if __name__ == "__main__":
    main()
