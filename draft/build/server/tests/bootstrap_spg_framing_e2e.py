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
TYPED_FIELDS = {
    "functions": (
        "implHash", "canonicalBody", "providedContractHash",
        "functionSignatureHash", "arch", "os",
    ),
    "function_signatures": ("functionSignatureHash", "functionSignatureContent"),
}


def frame(payload, raw=1, *, compressed=None):
    length = len(payload) if compressed is None else compressed
    return struct.pack("<II", length, raw) + bytes(32) + payload


def literal(data):
    length = len(data)
    if length < 15:
        return bytes((length << 4,)) + data
    blocks, tail = divmod(length - 15, 255)
    return b"\xf0" + b"\xff" * blocks + bytes((tail,)) + data


def run_case(artifact, name, data, status, stdout=b"", args=()):
    result = subprocess.run([artifact, *args], input=data, capture_output=True, timeout=10)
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
        if mode == 0 {
            match stdlib::io::write_all(&mut stdout, &raw[..raw_length]) {
                Ok(()) => (),
                Err(_) => return 2,
            }
        } else {
            let end: Usize = if mode == 1 { 48 } else { 16 };
            let mut base: Usize = 0;
            while base < end {
                let mut start: Usize = 0;
                let mut length: Usize = 0;
                let mut byte: Usize = 0;
                while byte < 4 {
                    start |= (fields[base + byte] as Usize) << (byte * 8);
                    length |= (fields[base + 4 + byte] as Usize) << (byte * 8);
                    byte += 1;
                }
                match stdlib::io::write_all(&mut stdout, &fields[base + 4..base + 8]) {
                    Ok(()) => (),
                    Err(_) => return 2,
                }
                match stdlib::io::write_all(&mut stdout, &raw[start..start + length]) {
                    Ok(()) => (),
                    Err(_) => return 2,
                }
                base += 8;
            }
        }
    """ + anchor)
    workspace = client.call("open_workspace", {"snapshot_id": snapshot["snapshot_id"]})
    state = {"workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"]}
    observed = client.call("apply_change_set", {
        **state,
        "idempotency_key": "observe-decoded-bytes",
        "operations": [
            {"op": "set_version", "version": "byte-observer", "expected_version": snapshot["version"]},
            {"op": "put_function", "id": "observe", "signature": "(args: LaunchArgs) -> ExitStatus",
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


def field_bytes(values):
    return b"".join(struct.pack("<I", len(value)) + value for value in values)


def check_typed(artifact, observer, client, snapshot, package):
    for table, names in TYPED_FIELDS.items():
        dump = (package / f"{table}.dump").read_bytes()
        inspected = client.call("inspect_spg", {"snapshot_id": snapshot["snapshot_id"], "table": table})
        rows = inspected["tables"][table]
        expected = bytearray()
        for _, row in sorted(rows.items()):
            assert set(row) == set(names), (table, row.keys())
            expected.extend(field_bytes(row[name].encode("utf-8") for name in names))
        name = f"{package.name} {table}"
        run_case(artifact, name, dump, 0, args=[table])
        run_case(observer, name, dump, 0, bytes(expected), args=[table])


def protobuf_field(number, value):
    length = len(value)
    encoded = bytearray((number << 3 | 2,))
    while length >= 128:
        encoded.append(length & 127 | 128)
        length >>= 7
    encoded.append(length)
    encoded.extend(value)
    return bytes(encoded)


def typed_dump(record):
    return MAGIC + frame(literal(record), len(record))


def check_typed_edges(artifact, observer):
    digest = b"a" * 64
    source = b"{ /*" + b"x" * 16400 + " e\u0301, é, 🐈 */ }\n".encode("utf-8")
    values = (digest, source, digest, digest, b"", b"")
    fields = [protobuf_field(number, value) for number, value in zip((2, 4, 5, 6, 7, 8), values)]
    record = b"".join(fields)
    run_case(observer, "exact UTF-8 and present empty selectors", typed_dump(record), 0,
             field_bytes(values), args=["functions"])
    run_case(artifact, "wrong table", typed_dump(record), 1, args=["function_signatures"])
    run_case(artifact, "unknown table argument", MAGIC, 1, args=["constants"])
    run_case(artifact, "extra table argument", MAGIC, 1, args=["functions", "function_signatures"])

    signature = protobuf_field(1, digest) + protobuf_field(2, b"() -> ExitStatus")
    cases = {
        "missing last required function field": (b"".join(fields[:-1]), "functions"),
        "missing required signature text": (protobuf_field(1, digest), "function_signatures"),
        "duplicate function body": (b"".join([*fields[:2], fields[1], *fields[2:]]), "functions"),
        "noncanonical field order": (b"".join([fields[1], fields[0], *fields[2:]]), "functions"),
        "unsupported foreign function arm": (b"".join([fields[0], *fields[2:], protobuf_field(9, b"\x00")]), "functions"),
        "extra wire field": (signature + protobuf_field(3, b"x"), "function_signatures"),
        "wrong wire type": (b"\x08\x01" + protobuf_field(2, b"()"), "function_signatures"),
        "nonminimal length": (b"\x0a\xc0\x00" + digest + protobuf_field(2, b"()"), "function_signatures"),
        "truncated length": (protobuf_field(1, digest) + b"\x12\x80", "function_signatures"),
        "truncated string": (signature[:-1], "function_signatures"),
        "noncanonical hash spelling": (protobuf_field(1, b"A" * 64) + protobuf_field(2, b"()"), "function_signatures"),
    }
    for invalid in (b"\xc0\x80", b"\xed\xa0\x80", b"\xf4\x90\x80\x80", b"\xe2\x82"):
        cases[f"invalid UTF-8 {invalid.hex()}"] = (
            b"".join([fields[0], protobuf_field(4, invalid), *fields[2:]]), "functions",
        )
    for name, (raw, table) in cases.items():
        run_case(artifact, name, typed_dump(raw), 1, args=[table])


def main():
    executable = Path(sys.argv[1]).resolve(strict=True)
    extra = [Path(arg).resolve(strict=True) for arg in sys.argv[2:]]
    extra_dumps = [path for path in extra if path.is_file()]
    extra_packages = [path for path in extra if path.is_dir()]
    with tempfile.TemporaryDirectory() as directory:
        try:
            with server(executable, Path(directory) / "state") as client:
                system = {}
                for dependency in ("builtin", "syscalls", "stdlib"):
                    system[dependency] = client.call("import_package", {"path": str(PACKAGES / dependency)})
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
                check_typed(built["artifact"], observer, client, snapshot, PACKAGE)
                check_typed(built["artifact"], observer, client, system["stdlib"], PACKAGES / "stdlib")
                for package in extra_packages:
                    imported = client.call("import_package", {"path": str(package)})
                    check_typed(built["artifact"], observer, client, imported, package)
                check_typed_edges(built["artifact"], observer)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_spg_framing_e2e: passed")


if __name__ == "__main__":
    main()
