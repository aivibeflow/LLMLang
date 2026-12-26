"""Exercise LLMLang SPG framing and decoding through native MCP builds."""

import argparse
import base64
import ctypes
from ctypes.util import find_library
import hashlib
import json
import shutil
import os
from pathlib import Path
import re
import struct
import subprocess
import tempfile

from mcp_e2e import local, server, shutdown_suite_daemons


PACKAGES = Path(__file__).resolve().parents[3] / "packages"
MAGIC = b"LLSPG\x0b\r\n"
MAX_RAW = 1 << 20
MAX_COMPRESSED = MAX_RAW + MAX_RAW // 255 + 16
PACKAGE = Path(__file__).resolve().parent / "fixtures/bootstrap_spg_framing"


def historical_package(name):
    """Resolve the V15 comparison graph independently of current publications."""
    return (PACKAGE.parent if name in (PACKAGE.name, "bootstrap_scalar_stdio", "bootstrap_rust_compiller") else PACKAGES) / name


TYPED_FIELDS = {
    "functions": (
        "implHash", "canonicalBody", "providedContractHash",
        "functionSignatureHash", "arch", "os",
    ),
    "function_signatures": ("functionSignatureHash", "functionSignatureContent"),
}


def frame(payload, raw=1, *, compressed=None, digest=bytes(32)):
    length = len(payload) if compressed is None else compressed
    return struct.pack("<II", length, raw) + digest + payload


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
    # Instrument the checked-in scanner in an isolated MCP test workspace.
    # Expose decoded bytes while preserving the production decoder pins.
    binding, = json.loads((PACKAGE / "bindings.json").read_text(encoding="utf-8"))
    functions = json.loads((PACKAGE / "functions.json").read_text(encoding="utf-8"))
    entry = next(row for row in functions if row["implHash"] == binding["implHash"])
    anchor = "payload_used = 0 ;"
    scan, = [row for row in functions if anchor in row["canonicalBody"]]
    body = scan["canonicalBody"]
    assert body.count(anchor) == 1
    body = body.replace("{", """{
        let arg_count = slice::len(args);
        let command = if arg_count > 0 { &args[0][..] } else { &b""[..] };
        let first = if arg_count > 1 { &args[1][..] } else { &b""[..] };
        let second = &b""[..];
        let third = &b""[..];
        let fourth = &b""[..];
        let fifth = &b""[..];
        let sixth = &b""[..];
    """, 1)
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


def digest_material(table, values):
    names = {
        "functions": (
            "impl_hash", "canonical_body", "provided_contract_hash",
            "function_signature_hash", "arch", "os",
        ),
        "function_signatures": ("function_signature_hash", "function_signature_content"),
    }
    row = {name: value.decode("utf-8") for name, value in zip(names[table], values)}
    logical = {"content": row, "key": values[0].decode("utf-8")}
    return b"llmlang-spg-content/v1\0" + json.dumps(
        logical, ensure_ascii=False, sort_keys=True, separators=(",", ":"),
    ).encode("utf-8")


def check_typed(artifact, observer, client, snapshot, package):
    for table, names in TYPED_FIELDS.items():
        dump = (package / f"{table}.dump").read_bytes()
        inspected = client.call("inspect_spg", {"snapshot_id": snapshot["snapshot_id"], "table": table})
        rows = inspected["tables"][table]
        expected = bytearray()
        index = {}
        offset = len(MAGIC)
        for key, row in sorted(rows.items()):
            assert set(row) == set(names) and row[names[0]] == key, (table, row)
            values = tuple(row[name].encode("utf-8") for name in names)
            expected.extend(field_bytes(values))
            digest = hashlib.sha256(digest_material(table, values)).digest()
            assert dump[offset + 8:offset + 40] == digest, (table, offset, digest.hex())
            index[digest.hex()] = offset
            compressed, = struct.unpack_from("<I", dump, offset)
            offset += 40 + compressed
        assert offset == len(dump), (table, offset, len(dump))
        index_path = package / f"{table}.index.json"
        assert index == json.loads(index_path.read_text(encoding="utf-8"))
        name = f"{package.name} {table}"
        run_case(artifact, name, dump, 0, args=[table])
        run_case(artifact, f"{name} with saved index", dump, 0, args=[table, index_path])
        run_case(observer, name, dump, 0, bytes(expected), args=[table, index_path])
        if rows:
            corrupted = bytearray(dump)
            corrupted[len(MAGIC) + 8] ^= 1
            run_case(artifact, f"{name} frame digest mismatch", corrupted, 1, args=[table, index_path])
            run_case(artifact, f"{name} framing-only control", corrupted, 0)


def protobuf_field(number, value):
    length = len(value)
    encoded = bytearray((number << 3 | 2,))
    while length >= 128:
        encoded.append(length & 127 | 128)
        length >>= 7
    encoded.append(length)
    encoded.extend(value)
    return bytes(encoded)


def typed_dump(record, table, values):
    digest = hashlib.sha256(digest_material(table, values)).digest()
    return MAGIC + frame(literal(record), len(record), digest=digest)


def check_typed_edges(artifact, observer):
    digest = b"a" * 64
    source = b"{ /*" + b"x" * 16400 + bytes(range(32)) + b'"\\' + " e\u0301, é, 🐈 */ }\n".encode("utf-8")
    values = (digest, source, digest, digest, b"", b"")
    fields = [protobuf_field(number, value) for number, value in zip((2, 4, 5, 6, 7, 8), values)]
    record = b"".join(fields)
    dump = typed_dump(record, "functions", values)
    run_case(observer, "exact UTF-8, JSON escapes and present empty selectors", dump, 0,
             field_bytes(values), args=["functions"])
    run_case(artifact, "wrong table", dump, 1, args=["function_signatures"])
    run_case(artifact, "unknown table argument", MAGIC, 1, args=["constants"])
    run_case(artifact, "extra table argument", MAGIC, 1, args=["functions", "function_signatures", "extra"])

    signature_values = (digest, b"() -> ExitStatus")
    signature = protobuf_field(1, digest) + protobuf_field(2, signature_values[1])
    base_length = len(digest_material("function_signatures", signature_values))
    for boundary in (55, 56, 63, 0):
        padded = signature_values[1] + b" " * ((boundary - base_length) % 64)
        candidate = protobuf_field(1, digest) + protobuf_field(2, padded)
        dump = typed_dump(candidate, "function_signatures", (digest, padded))
        run_case(artifact, f"SHA-256 padding at {boundary} bytes", dump, 0, args=["function_signatures"])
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
        valid_values = values if table == "functions" else signature_values
        run_case(artifact, name, typed_dump(raw, table, valid_values), 1, args=[table])


def index_bytes(entries):
    return (json.dumps(entries, sort_keys=True, separators=(",", ":")) + "\n").encode("ascii")


def frames(dump):
    result = []
    offset = len(MAGIC)
    while offset < len(dump):
        compressed, = struct.unpack_from("<I", dump, offset)
        end = offset + 40 + compressed
        result.append(dump[offset:end])
        offset = end
    assert offset == len(dump)
    return result


def projected_index(dump_frames):
    offset = len(MAGIC)
    index = {}
    for record in dump_frames:
        digest = record[8:40].hex()
        assert digest not in index
        index[digest] = offset
        offset += len(record)
    return index


def check_index_edges(artifact, work):
    table = "functions"
    dump = (PACKAGE / f"{table}.dump").read_bytes()
    records = frames(dump)
    entries = projected_index(records)
    first, second = list(entries)[:2]
    original = index_bytes(entries)
    cases = {
        "wrong frame offset": index_bytes({**entries, first: entries[second]}),
        "missing digest entry": index_bytes({key: value for key, value in entries.items() if key != first}),
        "unmatched extra digest entry": index_bytes({**entries, "0" * 64: len(MAGIC)}),
        "duplicate digest entry": original.replace(
            f'"{first}":{entries[first]}'.encode(),
            f'"{first}":{entries[first]},"{first}":{entries[first]}'.encode(),
        ),
        "offset before first frame": index_bytes({**entries, first: len(MAGIC) - 1}),
        "offset overflows u64": index_bytes({**entries, first: 1 << 64}),
        "decimal offset with leading zero": original.replace(
            f'"{first}":{entries[first]}'.encode(), f'"{first}":0{entries[first]}'.encode(),
        ),
        "noncanonical index key order": (
            json.dumps(dict(reversed(sorted(entries.items()))), separators=(",", ":")) + "\n"
        ).encode("ascii"),
        "trailing whitespace": original[:-1] + b" \n",
        "missing final newline": original[:-1],
        "index byte limit": b" " * 196609,
        "index entry limit": index_bytes({f"{i:064x}": 8 for i in range(2049)}),
    }
    index_path = work / "test.index.json"
    for name, data in cases.items():
        index_path.write_bytes(data)
        run_case(artifact, name, dump, 1, args=[table, index_path])

    # Each record has a valid digest, and the synthetic index has the correct
    # offsets for the reversed order. The key order alone must fail.
    unordered = list(reversed(records))
    index_path.write_bytes(index_bytes(projected_index(unordered)))
    run_case(artifact, "unordered record keys with matched index offsets",
             MAGIC + b"".join(unordered), 1, args=[table, index_path])
    run_case(artifact, "unordered record keys", MAGIC + b"".join(unordered), 1, args=[table])

    # These records have the same key but different valid content digests.
    table = "function_signatures"
    key = b"a" * 64
    duplicate = [
        typed_dump(protobuf_field(1, key) + protobuf_field(2, text), table, (key, text))[len(MAGIC):]
        for text in (b"() -> I32", b"() -> I64")
    ]
    index_path.write_bytes(index_bytes(projected_index(duplicate)))
    run_case(artifact, "duplicate record keys with distinct indexed digests",
             MAGIC + b"".join(duplicate), 1, args=[table, index_path])
    run_case(artifact, "duplicate record keys", MAGIC + b"".join(duplicate), 1, args=[table])

    index_path.write_bytes(b"{}\n")
    run_case(artifact, "empty dump and canonical index", MAGIC, 0, args=[table, index_path])
    index_path.write_bytes(index_bytes({first: 8}))
    run_case(artifact, "empty dump and nonempty index", MAGIC, 1, args=[table, index_path])
    run_case(artifact, "missing index file", MAGIC, 2, args=[table, work / "missing.index.json"])


def check_package(artifact, snapshot, package):
    run_case(artifact, f"{package.name} declared inputs", b"", 0, args=("package", package))
    run_case(artifact, f"{package.name} requested snapshot", b"", 0,
             args=("package", package, snapshot["snapshot_id"]))
    run_case(artifact, f"{package.name} wrong requested snapshot", b"", 1,
             args=("package", package, "0" * 64))


def write_metadata(path, content):
    path.write_text(json.dumps(content, separators=(",", ":")) + "\n", encoding="utf-8")


def check_package_edges(artifact, work):
    package = work / "package"
    shutil.copytree(PACKAGE, package)
    manifest_path = package / "manifest.json"
    package_path = package / "package.json"
    manifest = json.loads(manifest_path.read_bytes())
    declaration = json.loads(package_path.read_bytes())
    for label, candidate in {
        "unsupported repository profile": {**manifest, "profile": "llmlang.spg.tables.v17"},
        "unsupported language edition": {**manifest, "language_version": "2.5.8.1.0"},
        "wrong registry digest": {**manifest, "language_component_registry_digest": "0" * 64},
        "missing declared dependency": {**manifest, "dependencies": {"builtin": "0.4.32"}},
        "wrong declared stdlib pin": {**manifest, "dependencies": {"builtin": "0.4.32", "stdlib": "0.9.40"}},
        "extra direct dependency": {**manifest, "dependencies": {**manifest["dependencies"], "syscalls": "39"}},
        "missing profile": {key: value for key, value in manifest.items() if key != "profile"},
    }.items():
        write_metadata(manifest_path, candidate)
        run_case(artifact, label, b"", 1, args=("package", package))
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    run_case(artifact, "noncanonical manifest spelling", b"", 1, args=("package", package))
    manifest_path.unlink()
    run_case(artifact, "missing manifest file", b"", 2, args=("package", package))
    write_metadata(manifest_path, manifest)

    for label, candidate in {
        "missing snapshot declaration": {key: value for key, value in declaration.items() if key != "snapshot_id"},
        "malformed snapshot spelling": {**declaration, "snapshot_id": "A" * 64},
        "invalid selected binding version": {**declaration, "selection": {"version": "..", "entry_point": None}},
        "missing selected binding version": {**declaration, "selection": {"version": None, "entry_point": None}},
        "unsupported entry point selection": {
            **declaration, "selection": {**declaration["selection"], "entry_point": "0" * 64},
        },
        "invalid package name": {**declaration, "name": "not/a/name"},
    }.items():
        write_metadata(package_path, candidate)
        run_case(artifact, label, b"", 1, args=("package", package))
    write_metadata(package_path, declaration)

    functions_index = package / "functions.index.json"
    functions = functions_index.read_bytes()
    functions_index.unlink()
    run_case(artifact, "missing requested functions index", b"", 2, args=("package", package))
    functions_index.write_bytes(functions)

    signature_index = package / "function_signatures.index.json"
    signature_dump = package / "function_signatures.dump"
    signature_row = json.loads((package / "function_signatures.json").read_bytes())[0]
    key = signature_row["functionSignatureHash"].encode("ascii")
    altered = signature_row["functionSignatureContent"].encode("utf-8") + b" "
    raw = protobuf_field(1, key) + protobuf_field(2, altered)
    dump = typed_dump(raw, "function_signatures", (key, altered))
    signature_dump.write_bytes(dump)
    signature_index.write_bytes(index_bytes(projected_index(frames(dump))))
    run_case(artifact, "altered signature with an agreeing frame and index", dump, 0,
             args=("function_signatures", signature_index))
    run_case(artifact, "signature identity does not match the manifest and text", b"", 1,
             args=("package", package))
    signature_dump.write_bytes(MAGIC)
    signature_index.write_bytes(b"{}\n")
    run_case(artifact, "valid empty signature pair", MAGIC, 0, args=("function_signatures", signature_index))
    run_case(artifact, "function has no local signature pin", b"", 1, args=("package", package))


def selected_pins(client, snapshot, package):
    def rows(table):
        return client.call("inspect_spg", {
            "snapshot_id": snapshot["snapshot_id"],
            "table": table,
        })["tables"][table].values()

    metadata = json.loads((package / "package.json").read_bytes())
    name = metadata["name"] + ".main"
    version, = [row for row in rows("versions") if row["version"] == metadata["selection"]["version"]]
    interface, = [row for row in rows("interfaces") if row["name"] == name]
    binding, = [
        row for row in rows("bindings")
        if (row["versionHash"], row["interfaceHash"], row["arch"], row["os"])
        == (version["versionHash"], interface["interfaceHash"], "x86_64", "linux")
    ]
    contract = interface["publicContractHash"]
    assert any(row["contractHash"] == contract and row["contractKind"] == "function"
               for row in rows("contracts"))
    return name, binding, contract


def canonical_row_digest(key, content):
    material = json.dumps({"key": key, "content": content}, sort_keys=True,
                          ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(b"llmlang-spg-content/v1\0" + material).digest()


def binding_frame(binding):
    names = ("version_hash", "interface_hash", "impl_hash", "arch", "os")
    values = tuple(binding[name] for name in ("versionHash", "interfaceHash", "implHash", "arch", "os"))
    key = ":".join(values[i] for i in (0, 1, 3, 4))
    digest = canonical_row_digest(key, dict(zip(names, values)))
    raw = b"".join(protobuf_field(i, value.encode("utf-8")) for i, value in zip((2, 3, 4, 6, 7), values))
    return frame(literal(raw), len(raw), digest=digest)


def replace_table(package, name, records):
    (package / f"{name}.dump").write_bytes(MAGIC + b"".join(records))
    (package / f"{name}.index.json").write_bytes(index_bytes(projected_index(records)))


def check_selected_binding(artifact, client, snapshot, package, work):
    name, binding, contract = selected_pins(client, snapshot, package)
    args = ("resolve", package, name)
    expected = (binding["implHash"] + "\n" + contract + "\n").encode("ascii")
    run_case(artifact, "resolve named Linux binding", b"", 0, expected, args=args)
    run_case(artifact, "resolve with requested pins", b"", 0, expected,
             args=(*args, binding["implHash"], contract))
    check_selected_fields(artifact, package, name, binding["implHash"], contract, work)
    run_case(artifact, "wrong requested implementation pin", b"", 1,
             args=(*args, "0" * 64, contract))
    run_case(artifact, "wrong requested contract pin", b"", 1,
             args=(*args, binding["implHash"], "0" * 64))
    namespace = name.rsplit(".", 1)[0]
    run_case(artifact, "absent named interface", b"", 1,
             args=("resolve", package, namespace + ".missing"))

    modified = work / (package.name + "-selected")
    shutil.copytree(package, modified)
    modified_args = ("resolve", modified, name)
    metadata = modified / "package.json"
    original = metadata.read_bytes()
    changed = json.loads(original)
    changed["selection"]["version"] = "missing-version"
    write_metadata(metadata, changed)
    run_case(artifact, "missing selection row", b"", 1, args=modified_args)
    run_case(artifact, "declaration scan control", b"", 0, args=("package", modified))
    metadata.write_bytes(original)

    dump = modified / "bindings.dump"
    index = modified / "bindings.index.json"
    originals = (dump.read_bytes(), index.read_bytes())
    wrong_index = json.loads(originals[1])
    wrong_index[next(iter(wrong_index))] += 1
    index.write_bytes(index_bytes(wrong_index))
    run_case(artifact, "selected binding has a wrong saved index offset", b"", 1, args=modified_args)

    functions = json.loads((package / "functions.json").read_bytes())
    alternative = next(row["implHash"] for row in functions if row["implHash"] != binding["implHash"])
    replace_table(modified, "bindings", [binding_frame({**binding, "implHash": alternative})])
    run_case(artifact, "changed binding with valid frame digest and index", b"", 1, args=modified_args)
    dump.write_bytes(originals[0])
    index.write_bytes(originals[1])

    replace_table(modified, "contracts", [])
    run_case(artifact, "missing required contract with an agreeing empty index", b"", 1, args=modified_args)
    shutil.copyfile(package / "contracts.dump", modified / "contracts.dump")
    shutil.copyfile(package / "contracts.index.json", modified / "contracts.index.json")

    source_frames = frames((package / "functions.dump").read_bytes())
    sorted_functions = sorted(functions, key=lambda row: row["implHash"])
    selected = next(i for i, row in enumerate(sorted_functions) if row["implHash"] == binding["implHash"])
    altered = {**sorted_functions[selected], "providedContractHash": "0" * 64}
    values = tuple(altered[field].encode("utf-8") for field in TYPED_FIELDS["functions"])
    raw = b"".join(protobuf_field(i, value) for i, value in zip((2, 4, 5, 6, 7, 8), values))
    changed_frames = source_frames.copy()
    changed_frames[selected] = typed_dump(raw, "functions", values)[len(MAGIC):]
    replace_table(modified, "functions", changed_frames)
    run_case(artifact, "provided contract differs from the required pin", b"", 1, args=modified_args)
    run_case(artifact, "altered function frame and index control", b"", 0, args=("package", modified))

    remaining = [record for i, record in enumerate(source_frames) if i != selected]
    replace_table(modified, "functions", remaining)
    run_case(artifact, "missing selected implementation with an agreeing index", b"", 1, args=modified_args)
    run_case(artifact, "function table control without selection", b"", 0, args=("package", modified))


def check_selected_fields(artifact, package, name, implementation, contract, work):
    metadata = json.loads((package / "package.json").read_bytes())
    functions = json.loads((package / "functions.json").read_bytes())
    signatures = json.loads((package / "function_signatures.json").read_bytes())
    function, = (row for row in functions if row["implHash"] == implementation)
    signature_pin = function["functionSignatureHash"]
    signature, = (row for row in signatures if row["functionSignatureHash"] == signature_pin)
    function_values = tuple(function[field].encode("utf-8") for field in TYPED_FIELDS["functions"])
    signature_values = tuple(signature[field].encode("utf-8") for field in TYPED_FIELDS["function_signatures"])
    expected = field_bytes((*function_values, *signature_values))
    pins = (name, metadata["snapshot_id"], implementation, contract, signature_pin)
    args = ("selected-fields", package, *pins)
    run_case(artifact, "export exact selected fields", b"", 0, expected, args=args)
    for position, invalid in enumerate((name.rsplit(".", 1)[0] + ".missing", *("0" * 64,) * 4)):
        bad = (*pins[:position], invalid, *pins[position + 1:])
        run_case(artifact, f"wrong selected-fields argument {position}", b"", 1,
                 args=("selected-fields", package, *bad))
    run_case(artifact, "missing signature argument", b"", 1, args=args[:-1])
    run_case(artifact, "extra selected-fields argument", b"", 1, args=(*args, signature_pin))

    modified = work / (metadata["name"] + "-export")
    shutil.copytree(package, modified)
    modified_args = ("selected-fields", modified, *pins)
    dump = modified / "functions.dump"
    records = frames(dump.read_bytes())
    selected = sorted(row["implHash"] for row in functions).index(implementation)
    changed_values = (function_values[0], function_values[1] + b"\n", *function_values[2:])
    raw = b"".join(protobuf_field(tag, value)
                   for tag, value in zip((2, 4, 5, 6, 7, 8), changed_values, strict=True))
    changed = records.copy()
    changed[selected] = typed_dump(raw, "functions", changed_values)[len(MAGIC):]
    replace_table(modified, "functions", changed)
    run_case(artifact, "changed function passes its frame hash and index", b"", 0,
             args=("package", modified))
    run_case(artifact, "changed selected function fails the snapshot", b"", 1, args=modified_args)
    replace_table(modified, "functions", records)

    dump = modified / "function_signatures.dump"
    records = frames(dump.read_bytes())
    selected = sorted(row["functionSignatureHash"] for row in signatures).index(signature_pin)
    replace_table(modified, "function_signatures", [record for i, record in enumerate(records) if i != selected])
    run_case(artifact, "absent selected signature", b"", 1, args=modified_args)
    replace_table(modified, "function_signatures", records)

    # A late failure must not leak either buffered row.
    dump = modified / "versions.dump"
    original = dump.read_bytes()
    dump.write_bytes(original[:-1])
    run_case(artifact, "truncated version frame after selected rows", b"", 1, args=modified_args)
    dump.unlink()
    run_case(artifact, "missing version table after selected rows", b"", 1, args=modified_args)


def logical_dump_row(row):
    return {re.sub(r"[A-Z]", lambda match: "_" + match[0].lower(), key): value for key, value in row.items()}


def logical_member_type(member):
    return member["scalar"] if "scalar" in member else logical_dump_row(member)


def logical_structure(declaration):
    logical = logical_dump_row(declaration)
    logical.setdefault("parents", [])
    logical["fields"] = [
        {"name": field["name"], "type": logical_member_type(field["kind"])}
        for field in declaration["fields"]
    ]
    return logical


def snapshot_projection(client, snapshot, package):
    metadata = json.loads((package / "package.json").read_bytes())
    manifest = json.loads((package / "manifest.json").read_bytes())
    del manifest["profile"]
    raw = client.call("inspect_spg", {"snapshot_id": snapshot["snapshot_id"]})["tables"]
    tables = {}
    for table in sorted(raw):
        if table in ("constants", "exports") and not raw[table]:
            continue
        rows = {}
        for key, row in sorted(raw[table].items()):
            logical = logical_dump_row(row)
            if table == "contracts":
                logical.setdefault("review_records", [])
                logical.setdefault("user_request_texts", [])
            if table == "contract_rules" and "predicate" in logical:
                logical["predicate"] = logical["predicate"]["expression"]
            if table == "constants":
                enumeration = logical["canonical_declaration"]["enumeration"]
                logical["canonical_declaration"] = {
                    "kind": "enum",
                    "copy_policy": "forbidden" if enumeration.get("copyForbidden") else "copyable",
                    "variants": [{"name": item["name"], "payload": item.get("payload", [])}
                                 for item in enumeration["variants"]],
                }
            if table == "structures":
                logical["canonical_declaration"] = logical_structure(logical["canonical_declaration"])
            if table == "structure_types":
                logical["ordered_member_types"] = [
                    logical_member_type(member) for member in logical["ordered_member_types"]
                ]
            if table in ("constants", "structures", "structure_types", "verification_runs"):
                # Match field ordering in nested logical objects as well as the row.
                logical = json.loads(json.dumps(logical, sort_keys=True))
            rows[key] = dict(sorted(logical.items()))
        tables[table] = rows
    return {"name": metadata["name"], "selection": metadata["selection"],
            "manifest": manifest, "tables": tables}


def snapshot_hash(program):
    material = json.dumps(["llmlang-server-snapshot/v1", program],
                          ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(material).hexdigest()


def check_snapshot(artifact, client, imported, package, work):
    program = snapshot_projection(client, imported, package)
    expected = imported["snapshot_id"]
    assert snapshot_hash(program) == expected, (package, expected, snapshot_hash(program))
    run_case(artifact, "recompute real package snapshot", b"", 0, args=("snapshot", package, expected))
    run_case(artifact, "validate declaration without an external pin", b"", 0, args=("snapshot", package))

    modified = work / (package.name + "-snapshot")
    shutil.copytree(package, modified)
    if package == PACKAGE:
        # A known historical manifest is still valid metadata in isolation.
        # It cannot authenticate the active snapshot, even with identical rows.
        manifest_path = modified / "manifest.json"
        active = manifest_path.read_bytes()
        assert json.loads(active)["dependencies"] == {"builtin": "0.4.32", "stdlib": "0.9.42"}
        archived = active.replace(b'"stdlib":"0.9.42"', b'"stdlib":"0.9.41"')
        assert archived != active
        manifest_path.write_bytes(archived)
        run_case(artifact, "archived metadata syntax", b"", 0, args=("package", modified))
        run_case(artifact, "changed dependency with current snapshot", b"", 1,
                 args=("snapshot", modified, expected))
        manifest_path.write_bytes(active)
        run_case(artifact, "restored current dependency", b"", 0,
                 args=("snapshot", modified, expected))
    declaration = modified / "package.json"
    original = declaration.read_bytes()
    metadata = json.loads(original)
    declaration.write_bytes(original)
    changed = {**metadata, "selection": {**metadata["selection"], "version": "other-version"}}
    write_metadata(declaration, changed)
    run_case(artifact, "altered selected version", b"", 1, args=("snapshot", modified))
    run_case(artifact, "selected version syntax control", b"", 0, args=("package", modified))

    renamed = {**metadata, "name": metadata["name"] + "_renamed"}
    write_metadata(declaration, renamed)
    run_case(artifact, "canonical declaration whose name no longer matches the ID", b"", 1,
             args=("snapshot", modified))
    renamed["snapshot_id"] = snapshot_hash({**program, "name": renamed["name"]})
    write_metadata(declaration, renamed)
    run_case(artifact, "independently rehashed declaration", b"", 0,
             args=("snapshot", modified, renamed["snapshot_id"]))
    run_case(artifact, "original requested snapshot no longer matches", b"", 1,
             args=("snapshot", modified, expected))
    declaration.write_bytes(original)

    # Use a real, valid nonempty table to exercise rejection of unsupported contents.
    for suffix in ("dump", "index.json"):
        shutil.copyfile(PACKAGES / "stdlib" / f"constants.{suffix}", modified / f"constants.{suffix}")
    assert frames((modified / "constants.dump").read_bytes())
    run_case(artifact, "unsupported nonempty constants table", b"", 1, args=("snapshot", modified))
    for suffix in ("dump", "index.json"):
        shutil.copyfile(package / f"constants.{suffix}", modified / f"constants.{suffix}")

    # Change a timestamp while giving the replacement record its correct frame
    # digest and offset. The unchanged package snapshot must still fail.
    table = "verification_runs"
    records = frames((package / f"{table}.dump").read_bytes())
    row = dict(next(iter(program["tables"][table].values())))
    row["checked_at"] = str(int(row["checked_at"]) + 1)
    fields = ("run_id", "obligation_hash", "status", "toolchain_digest", "checked_at")
    raw = b"".join(protobuf_field(tag, row[key].encode("utf-8"))
                   for tag, key in zip((2, 3, 4, 5, 7), fields, strict=True))
    digest = canonical_row_digest(row["run_id"], row)
    replace_table(modified, table, [frame(literal(raw), len(raw), digest=digest), *records[1:]])
    run_case(artifact, "changed verification run with a valid frame digest and index", b"", 1,
             args=("snapshot", modified))



def check_builtin_snapshot(artifact, client, imported, work):
    builtin = PACKAGES / "builtin"
    program = snapshot_projection(client, imported, builtin)
    expected = imported["snapshot_id"]
    assert snapshot_hash(program) == expected, (expected, snapshot_hash(program))
    run_case(artifact, "builtin snapshot", b"", 0, args=("snapshot", builtin, expected))
    run_case(artifact, "incorrect requested builtin snapshot", b"", 1,
             args=("snapshot", builtin, "0" * 64))

    modified = work / "builtin-snapshot"
    shutil.copytree(builtin, modified)
    table = "contract_rules"
    records = frames((builtin / f"{table}.dump").read_bytes())
    key, row = next(iter(program["tables"][table].items()))
    row = {**row, "predicate": "false"}
    predicate = protobuf_field(2, row["predicate"].encode("utf-8"))
    raw = b"".join(protobuf_field(tag, row[field].encode("utf-8"))
                   for tag, field in ((2, "contract_hash"), (3, "rule_hash"), (4, "kind")))
    raw += protobuf_field(6, predicate)
    replace_table(modified, table, [
        frame(literal(raw), len(raw), digest=canonical_row_digest(key, row)), *records[1:],
    ])
    run_case(artifact, "changed builtin rule with a valid frame digest and index", b"", 1,
             args=("snapshot", modified, expected))


def check_syscalls_snapshot(artifact, expected, work):
    package = PACKAGES / "syscalls"
    for table, command in (("constants", "syscalls_constants"), ("contract_rules", "syscalls_rules")):
        run_case(artifact, f"real syscalls {table} dump and index",
                 (package / f"{table}.dump").read_bytes(), 0,
                 args=(command, package / f"{table}.index.json"))
    run_case(artifact, "real syscalls snapshot", b"", 0, args=("snapshot", package, expected))

    modified = work / "syscalls-snapshot"
    shutil.copytree(package, modified)
    table = "constants"
    raw_records = independent_decoder()
    records = frames((package / f"{table}.dump").read_bytes())
    by_key = {raw_records(MAGIC + record)[2:66].decode("ascii"): record for record in records}

    # Replace a real signed integer with another valid declaration. Rebuild the
    # constant identity, content digest, frame, order, and index independently.
    name = "syscalls.LINUX_AT_FDCWD"
    old = next(row for row in json.loads((package / "constants.json").read_bytes())
               if row["name"] == name)
    declaration = {"kind": "literal", "type": "I32", "value": "-101"}
    identity = json.dumps([name, declaration], separators=(",", ":")).encode("utf-8")
    key = hashlib.sha256(b"llmlang-constant/v1\0" + identity).hexdigest()
    row = {"canonical_declaration": declaration, "constant_hash": key, "name": name}
    wire = protobuf_field(2, key.encode("ascii")) + protobuf_field(3, name.encode("ascii"))
    # Zigzag(-101) is 201, encoded as the varint c9 01.
    wire += protobuf_field(5, protobuf_field(1, bytes((8, 4, 24, 201, 1))))
    del by_key[old["constantHash"]]
    by_key[key] = frame(literal(wire), len(wire), digest=canonical_row_digest(key, row))
    replace_table(modified, table, [record for _, record in sorted(by_key.items())])
    run_case(artifact, "changed syscalls constant has a valid identity and index",
             (modified / f"{table}.dump").read_bytes(), 0,
             args=("syscalls_constants", modified / f"{table}.index.json"))
    run_case(artifact, "changed valid constant breaks the syscalls snapshot", b"", 1,
             args=("snapshot", modified, expected))


def structure_binding_frame(row):
    fields = [(2, "versionHash"), (3, "name"), (4, "structImplHash")]
    if "arch" in row:
        fields.extend([(5, "arch"), (6, "os")])
    raw = b"".join(protobuf_field(tag, row[field].encode("utf-8")) for tag, field in fields)
    key = f'{row["versionHash"]}:{row["name"]}'
    if "arch" in row:
        key += f':{row["arch"]}:{row["os"]}'
    return frame(literal(raw), len(raw), digest=canonical_row_digest(key, logical_dump_row(row)))


def check_stdlib_bindings(artifact, package, expected, work):
    bindings = json.loads((package / "bindings.json").read_bytes())
    structures = json.loads((package / "structure_bindings.json").read_bytes())
    version, = json.loads((package / "versions.json").read_bytes())
    def v4_digest(structure_rows):
        function_rows = sorted(bindings, key=lambda row: tuple(
            row[field] for field in ("versionHash", "interfaceHash", "arch", "os")))
        structure_rows = sorted(structure_rows, key=lambda row: (row["versionHash"], row["name"]))
        data = {"bindings": [logical_dump_row(row) for row in function_rows],
                "structure_bindings": [logical_dump_row(row) for row in structure_rows]}
        return canonical_row_digest("llmlang-server-bindings-v4", data).hex()

    assert len(bindings) == 42 and len(structures) == 4
    assert v4_digest(structures) == version["bindingHash"]
    run_case(artifact, "pinned stdlib binding identity", b"", 0,
             args=("stdlib-bindings", package, expected))
    run_case(artifact, "wrong requested stdlib snapshot", b"", 1,
             args=("stdlib-bindings", package, "0" * 64))
    run_case(artifact, "missing requested stdlib snapshot", b"", 1,
             args=("stdlib-bindings", package))

    modified = work / "stdlib-bindings"
    shutil.copytree(package, modified)
    args = ("stdlib-bindings", modified, expected)
    table = "structure_bindings"
    old_frames = frames((package / f"{table}.dump").read_bytes())
    # Re-encoding the unchanged rows independently must preserve all saved
    # content digests. Compressed bytes and therefore offsets may differ.
    structures.sort(key=lambda row: (row["versionHash"], row["name"]))
    encoded = [structure_binding_frame(row) for row in structures]
    assert [row[8:40] for row in encoded] == [row[8:40] for row in old_frames]
    replace_table(modified, table, encoded)
    run_case(artifact, "independently re-encoded structure bindings", b"", 0, args=args)

    target = next(i for i, row in enumerate(structures) if "arch" in row)
    altered = {**structures[target], "structImplHash": structures[0]["structImplHash"]}
    assert altered != structures[target]
    structures[target] = altered
    encoded[target] = structure_binding_frame(altered)
    replace_table(modified, table, encoded)
    run_case(artifact, "changed structure binding with valid digest and index", b"", 1, args=args)

    # Even a corresponding rehash of the version record cannot replace the
    # binding identity pinned alongside the trusted release.
    rebound = {**version, "bindingHash": v4_digest(structures)}
    assert rebound["bindingHash"] != version["bindingHash"]
    raw = b"".join(protobuf_field(tag, rebound[field].encode("utf-8")) for tag, field in
                   ((2, "versionHash"), (3, "version"), (4, "bindingHash")))
    digest = canonical_row_digest(rebound["versionHash"], logical_dump_row(rebound))
    replace_table(modified, "versions", [frame(literal(raw), len(raw), digest=digest)])
    run_case(artifact, "rehashed version cannot replace the pinned binding identity", b"", 1, args=args)


def stdlib_constant_record(name, variants):
    items = []
    encoded = []
    for variant in variants:
        member = protobuf_field(1, variant["name"].encode("utf-8"))
        payload = variant.get("payload", [])
        if payload:
            tags = {"I64": 5, "U64": 9}
            member += protobuf_field(2, bytes(tags[tag] for tag in payload))
        encoded.append(protobuf_field(2, member))
        items.append({"name": variant["name"], "payload": payload})
    declaration = {"copy_policy": "copyable", "kind": "enum", "variants": items}
    material = json.dumps([name, declaration], separators=(",", ":")).encode("utf-8")
    key = hashlib.sha256(b"llmlang-constant/v1\0" + material).hexdigest()
    row = {"canonical_declaration": declaration, "constant_hash": key, "name": name}
    raw = protobuf_field(2, key.encode("ascii")) + protobuf_field(3, name.encode("utf-8"))
    raw += protobuf_field(5, protobuf_field(2, b"".join(encoded)))
    return key, frame(literal(raw), len(raw), digest=canonical_row_digest(key, row))


def stdlib_rule_record(contract, kind, error, expression):
    body = {"kind": kind}
    if error is not None:
        body["error_label"] = error
    if expression is not None:
        body["predicate"] = expression
    rule = canonical_row_digest("llmlang-server-rule-v1", body).hex()
    key = f"{contract}:{rule}"
    row = {"contract_hash": contract, **body, "rule_hash": rule}
    raw = b"".join(protobuf_field(tag, value.encode("utf-8")) for tag, value in
                   ((2, contract), (3, rule), (4, kind)))
    if error is not None:
        raw += protobuf_field(5, error.encode("utf-8"))
    if expression is not None:
        raw += protobuf_field(6, protobuf_field(2, expression.encode("utf-8")))
    return key, frame(literal(raw), len(raw), digest=canonical_row_digest(key, row))


def check_stdlib_records(artifact, package, expected, work):
    run_case(artifact, "pinned stdlib records", b"", 0, args=("stdlib-records", package, expected))
    run_case(artifact, "wrong requested stdlib record snapshot", b"", 1,
             args=("stdlib-records", package, "0" * 64))
    run_case(artifact, "missing requested stdlib record snapshot", b"", 1,
             args=("stdlib-records", package))

    consts = json.loads((package / "constants.json").read_bytes())
    rules = json.loads((package / "contract_rules.json").read_bytes())
    constant_frames = {}
    rule_frames = {}
    assert len(consts) == 5 and len(rules) == 31
    for row in consts:
        key, encoded = stdlib_constant_record(row["name"], row["canonicalDeclaration"]["enumeration"]["variants"])
        assert key == row["constantHash"]
        constant_frames[key] = encoded
    for row in rules:
        key, encoded = stdlib_rule_record(row["contractHash"], row["kind"], row.get("errorLabel"),
                                         row.get("predicate", {}).get("expression"))
        assert key == f'{row["contractHash"]}:{row["ruleHash"]}'
        rule_frames[key] = encoded
    for table, records in (("constants", constant_frames), ("contract_rules", rule_frames)):
        saved = frames((package / f"{table}.dump").read_bytes())
        assert [records[key][8:40] for key in sorted(records)] == [frame[8:40] for frame in saved]
        assert index_bytes(projected_index(saved)) == (package / f"{table}.index.json").read_bytes()
        for key, saved_frame in zip(sorted(records), saved, strict=True):
            records[key] = saved_frame

    changed_constant = work / "stdlib-constant-change"
    shutil.copytree(package, changed_constant)
    old = next(row for row in consts if row["name"] == "stdlib.FileAccess")
    variants = old["canonicalDeclaration"]["enumeration"]["variants"]
    key, encoded = stdlib_constant_record(old["name"], [{"name": "OpenReadOnly"}, *variants[1:]])
    assert key != old["constantHash"]
    del constant_frames[old["constantHash"]]
    constant_frames[key] = encoded
    replace_table(changed_constant, "constants", [constant_frames[key] for key in sorted(constant_frames)])
    run_case(artifact, "new enum identity with a matching frame digest and index", b"", 1,
             args=("stdlib-records", changed_constant, expected))

    changed_rule = work / "stdlib-rule-change"
    shutil.copytree(package, changed_rule)
    old = next(row for row in rules if row["predicate"] == {"expression": "result == value - other"})
    key, encoded = stdlib_rule_record(old["contractHash"], old["kind"], None, "result == value + other")
    old_key = f'{old["contractHash"]}:{old["ruleHash"]}'
    assert key != old_key and key not in rule_frames
    del rule_frames[old_key]
    rule_frames[key] = encoded
    replace_table(changed_rule, "contract_rules", [rule_frames[key] for key in sorted(rule_frames)])
    run_case(artifact, "new rule identity with a matching frame digest and index", b"", 1,
             args=("stdlib-records", changed_rule, expected))


def stdlib_structure_hash(domain, value):
    canonical = json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(domain.encode("ascii") + b"\0" + b"2.5.8.1.1\0" + canonical).hexdigest()


def stdlib_structure_records(declaration):
    fields = []
    types = []
    wire_fields = []
    for field in declaration["fields"]:
        kind = field["kind"]
        if "scalar" in kind:
            value = kind["scalar"]
            wire = protobuf_field(1, value.encode("ascii"))
        else:
            value = {"constant_hash": kind["constantHash"]}
            wire = protobuf_field(4, kind["constantHash"].encode("ascii"))
        fields.append({"name": field["name"], "type": value})
        types.append(value)
        wire_fields.append(wire)

    shape = stdlib_structure_hash("llmlang-structure-shape/v1", ["struct", types])
    type_hash = stdlib_structure_hash("llmlang-structure-type/v2", [shape, types])
    logical = {"name": declaration["name"], "fields": fields, "parents": [],
               "copy_policy": declaration["copyPolicy"]}
    raw = protobuf_field(1, declaration["name"].encode("utf-8"))
    for field, member in zip(fields, wire_fields, strict=True):
        raw += protobuf_field(2, protobuf_field(1, field["name"].encode("utf-8")) + protobuf_field(2, member))
    raw += protobuf_field(4, logical["copy_policy"].encode("ascii"))
    if "resource" in declaration:
        logical["cleanup"] = declaration["cleanup"]
        logical["resource"] = declaration["resource"]
        resource = declaration["resource"]
        raw += protobuf_field(6, declaration["cleanup"].encode("ascii"))
        raw += protobuf_field(7, protobuf_field(1, resource["field"].encode("ascii"))
                             + protobuf_field(2, resource["profile"].encode("ascii")))
    impl = stdlib_structure_hash("llmlang-structure-declaration/v1", [type_hash, logical])
    type_row = {"aggregate_kind": "struct", "identity_hash": shape,
                "ordered_member_types": types, "type_hash": type_hash}
    declaration_row = {"canonical_declaration": logical, "struct_impl_hash": impl, "type_hash": type_hash}
    type_raw = protobuf_field(2, type_hash.encode("ascii")) + protobuf_field(3, shape.encode("ascii"))
    type_raw += protobuf_field(4, b"struct") + b"".join(protobuf_field(5, member) for member in wire_fields)
    decl_raw = protobuf_field(2, impl.encode("ascii")) + protobuf_field(3, type_hash.encode("ascii"))
    decl_raw += protobuf_field(5, raw)
    type_frame = frame(literal(type_raw), len(type_raw), digest=canonical_row_digest(type_hash, type_row))
    decl_frame = frame(literal(decl_raw), len(decl_raw), digest=canonical_row_digest(impl, declaration_row))
    return (impl, decl_frame), (type_hash, type_frame)


def check_stdlib_structures(artifact, package, expected, work):
    run_case(artifact, "pinned stdlib structures and types", b"", 0,
             args=("stdlib-structures", package, expected))
    run_case(artifact, "wrong requested structure snapshot", b"", 1,
             args=("stdlib-structures", package, "0" * 64))
    run_case(artifact, "missing requested structure snapshot", b"", 1,
             args=("stdlib-structures", package))

    declarations = json.loads((package / "structures.json").read_bytes())
    types = json.loads((package / "structure_types.json").read_bytes())
    assert len(declarations) == 4 and len(types) == 4
    decl_frames = {}
    type_frames = {}
    for row in declarations:
        (impl, decl_frame), (type_hash, type_frame) = stdlib_structure_records(row["canonicalDeclaration"])
        assert (impl, type_hash) == (row["structImplHash"], row["typeHash"])
        decl_frames[impl] = decl_frame
        type_frames[type_hash] = type_frame
    assert set(type_frames) == {row["typeHash"] for row in types}
    for table, records in (("structures", decl_frames), ("structure_types", type_frames)):
        saved = frames((package / f"{table}.dump").read_bytes())
        assert [records[key][8:40] for key in sorted(records)] == [frame[8:40] for frame in saved]
        assert (package / f"{table}.index.json").read_bytes() == index_bytes(projected_index(saved))
        for key, saved_frame in zip(sorted(records), saved, strict=True):
            records[key] = saved_frame

    changed_decl = work / "stdlib-structure-change"
    shutil.copytree(package, changed_decl)
    row = next(row for row in declarations if row["canonicalDeclaration"]["name"] == "stdlib.TransferError")
    original = row["canonicalDeclaration"]
    renamed = {**original, "name": "stdlib.ChangedTransferError"}
    (impl, encoded), (type_hash, _) = stdlib_structure_records(renamed)
    assert impl != row["structImplHash"] and type_hash == row["typeHash"]
    del decl_frames[row["structImplHash"]]
    decl_frames[impl] = encoded
    replace_table(changed_decl, "structures", [decl_frames[key] for key in sorted(decl_frames)])
    run_case(artifact, "rehashed declaration and index cannot replace release", b"", 1,
             args=("stdlib-structures", changed_decl, expected))

    changed_type = work / "stdlib-type-change"
    shutil.copytree(package, changed_type)
    fields = [{**original["fields"][0]}, {"name": "transferred", "kind": {"scalar": "I32"}}]
    _, (type_hash, encoded) = stdlib_structure_records({**original, "fields": fields})
    assert type_hash != row["typeHash"] and type_hash not in type_frames
    del type_frames[row["typeHash"]]
    type_frames[type_hash] = encoded
    replace_table(changed_type, "structure_types", [type_frames[key] for key in sorted(type_frames)])
    run_case(artifact, "rehashed shape and type with a valid index cannot replace release", b"", 1,
             args=("stdlib-structures", changed_type, expected))


def verification_obligation_record(content):
    material = json.dumps(["llmlang-verification-obligation/v1", content], sort_keys=True,
                          separators=(",", ":")).encode("ascii")
    key = hashlib.sha256(material).hexdigest()
    row = {**content, "obligation_hash": key}
    fields = ("obligation_hash", "kind", "caller_impl_hash", "callee_impl_hash", "struct_impl_hash",
              "public_contract_hash", "caller_required_contract_hash", "verification_context_hash")
    raw = b"".join(protobuf_field(tag, row[field].encode("ascii"))
                   for tag, field in enumerate(fields, 2) if field in row)
    return key, frame(literal(raw), len(raw), digest=canonical_row_digest(key, row))


def verification_run_record(content):
    fields = ("obligation_hash", "status", "toolchain_digest", "checked_at")
    values = [content[field] for field in fields]
    material = json.dumps(["llmlang-verification-run/v2", *values], separators=(",", ":")).encode("ascii")
    key = hashlib.sha256(material).hexdigest()
    raw = b"".join(protobuf_field(tag, value.encode("ascii"))
                   for tag, value in zip((2, 3, 4, 5, 7), [key, *values], strict=True))
    if "certificate" in content:
        certificate = content["certificate"]
        nested = protobuf_field(1, certificate["format"].encode("ascii"))
        nested += protobuf_field(2, base64.b64decode(certificate["payload"], validate=True))
        raw += protobuf_field(8, nested)
    row = {**content, "run_id": key}
    return key, frame(literal(raw), len(raw), digest=canonical_row_digest(key, row))


def verify_table_fixture(package, table, key_field, encode, count):
    rows = json.loads((package / f"{table}.json").read_bytes())
    saved = frames((package / f"{table}.dump").read_bytes())
    encoded = {}
    assert len(rows) == len(saved) == count
    for row in rows:
        content = logical_dump_row(row)
        expected_key = content.pop(key_field)
        key, record = encode(content)
        assert key == expected_key
        encoded[key] = record
    assert [encoded[key][8:40] for key in sorted(encoded)] == [record[8:40] for record in saved]
    assert index_bytes(projected_index(saved)) == (package / f"{table}.index.json").read_bytes()
    return dict(zip(sorted(encoded), saved, strict=True)), rows


def check_stdlib_verification(artifact, package, expected, work):
    args = ("stdlib-verification", package, expected)
    run_case(artifact, "pinned stdlib obligations and verification runs", b"", 0, args=args)
    run_case(artifact, "wrong requested verification snapshot", b"", 1, args=(*args[:-1], "0" * 64))
    run_case(artifact, "missing requested verification snapshot", b"", 1, args=args[:-1])

    table = "verification_obligations"
    records, rows = verify_table_fixture(package, table, "obligation_hash", verification_obligation_record, 93)
    modified = work / "stdlib-obligation-change"
    shutil.copytree(package, modified)
    row = logical_dump_row(next(row for row in rows if row["kind"] == "public_refinement"))
    old = row.pop("obligation_hash")
    key, record = verification_obligation_record({**row, "verification_context_hash": "e" * 64})
    assert key != old
    del records[old]
    records[key] = record
    replace_table(modified, table, [records[key] for key in sorted(records)])
    run_case(artifact, "rehashed public obligation and index cannot replace pinned release", b"", 1,
             args=("stdlib-verification", modified, expected))

    table = "verification_runs"
    records, rows = verify_table_fixture(package, table, "run_id", verification_run_record, 74)
    assert sum("certificate" in row for row in rows) == 2
    modified_run = work / "stdlib-run-change"
    shutil.copytree(package, modified_run)
    row = logical_dump_row(next(row for row in rows if "certificate" in row))
    old = row.pop("run_id")
    key, record = verification_run_record({**row, "checked_at": str(int(row["checked_at"]) + 1)})
    assert key != old
    original_record = records.pop(old)
    records[key] = record
    replace_table(modified_run, table, [records[key] for key in sorted(records)])
    run_case(artifact, "rehashed run identity and index cannot replace pinned release", b"", 1,
             args=("stdlib-verification", modified_run, expected))

    del records[key]
    for payload in (b"", b"altered certificate", bytes(10_000)):
        certificate = {**row["certificate"], "payload": base64.b64encode(payload).decode("ascii")}
        key, record = verification_run_record({**row, "certificate": certificate})
        assert key == old and record[8:40] != original_record[8:40]
        records[key] = record
        replace_table(modified_run, table, [records[key] for key in sorted(records)])
        run_case(artifact, f"changed {len(payload)}-byte certificate cannot replace pinned release", b"", 1,
                 args=("stdlib-verification", modified_run, expected))


def check_stdlib_snapshot(artifact, package, expected, work, program=None):
    if program is not None:
        assert snapshot_hash(program) == expected, (expected, snapshot_hash(program))
    run_case(artifact, "recompute the complete stdlib v15 snapshot", b"", 0,
             args=("snapshot", package, expected))
    run_case(artifact, "recompute stdlib snapshot against release declaration", b"", 0,
             args=("snapshot", package))
    run_case(artifact, "reject a different requested stdlib snapshot", b"", 1,
             args=("snapshot", package, "0" * 64))

    modified = work / "stdlib-snapshot-reencoded"
    shutil.copytree(package, modified)
    table = "structures"
    original_index = (package / f"{table}.index.json").read_bytes()
    records = sorted(stdlib_structure_records(row["canonicalDeclaration"])[0]
                     for row in json.loads((package / f"{table}.json").read_bytes()))
    replace_table(modified, table, [record for _, record in records])
    assert (modified / f"{table}.index.json").read_bytes() != original_index
    run_case(artifact, "full stdlib snapshot is independent of valid storage encoding", b"", 0,
             args=("snapshot", modified, expected))
    run_case(artifact, "release-file diagnostic still checks exact index bytes", b"", 1,
             args=("stdlib-structures", modified, expected))

    changed = work / "stdlib-snapshot-change"
    shutil.copytree(modified, changed)
    table = "verification_runs"
    records, rows = verify_table_fixture(package, table, "run_id", verification_run_record, 74)
    row = logical_dump_row(next(row for row in rows if "certificate" in row))
    old = row.pop("run_id")
    row["checked_at"] = str(int(row["checked_at"]) + 1)
    key, record = verification_run_record(row)
    assert key != old
    del records[old]
    records[key] = record
    replace_table(changed, table, [records[key] for key in sorted(records)])
    run_case(artifact, "rehashed run cannot match the complete pinned snapshot", b"", 1,
             args=("snapshot", changed, expected))
    if program is not None:
        runs = dict(program["tables"][table])
        del runs[old]
        runs[key] = dict(sorted({**row, "run_id": key}.items()))
        altered = {**program, "tables": {**program["tables"], table: dict(sorted(runs.items()))}}
        rebound = snapshot_hash(altered)
        assert rebound != expected
        metadata = json.loads((changed / "package.json").read_bytes())
        write_metadata(changed / "package.json", {**metadata, "snapshot_id": rebound})
        run_case(artifact, "independently rehashed snapshot cannot replace stdlib release", b"", 1,
                 args=("snapshot", changed))
        run_case(artifact, "caller cannot substitute a new stdlib release pin", b"", 1,
                 args=("snapshot", changed, rebound))


def check_kernel_catalog(artifact, imported, kernel, dependencies, work):
    bundle = work / "reader-bundle"
    names = ("builtin", "syscalls", "darwin_io", "stdlib")
    for name in names:
        shutil.copytree(PACKAGES / name, bundle / name)
    shutil.copytree(kernel, bundle / "bootstrap_scalar")
    index = {
        "profile": "llmlang.stage0.linux-x86_64.v1",
        "package": {"path": "bootstrap_scalar", "snapshot_id": imported["snapshot_id"]},
        "dependencies": [
            {"path": name, "snapshot_id": dependencies[name]["snapshot_id"]} for name in names
        ],
    }
    catalog = bundle / "stage0-bundle.json"
    catalog.write_text(json.dumps(index, indent=2), encoding="utf-8")
    args = ("catalog", bundle)
    run_case(artifact, "explicit kernel dependency declarations", b"", 0, args=args)
    for suffix in ("dump", "index.json"):
        shutil.copyfile(work / "stdlib-snapshot-reencoded" / f"structures.{suffix}",
                        bundle / "stdlib" / f"structures.{suffix}")
    run_case(artifact, "catalog authenticates equivalent stdlib storage encoding", b"", 0, args=args)

    for name, entries in (
        ("missing dependency entry", index["dependencies"][1:]),
        ("duplicate dependency entry", [index["dependencies"][0]] * 3),
        ("out of order dependencies", list(reversed(index["dependencies"]))),
        ("incorrect dependency snapshot pin", [
            {**index["dependencies"][0], "snapshot_id": "0" * 64}, *index["dependencies"][1:],
        ]),
        ("parent directory traversal", [
            {**index["dependencies"][0], "path": "../builtin"}, *index["dependencies"][1:],
        ]),
    ):
        write_metadata(catalog, {**index, "dependencies": entries})
        run_case(artifact, name, b"", 1, args=args)
    write_metadata(catalog, index)

    for field, value in (
        ("name", "other_syscalls"),
        ("selection", {"version": "40", "entry_point": None}),
        ("snapshot_id", "0" * 64),
    ):
        path = bundle / "syscalls" / "package.json"
        original = path.read_bytes()
        write_metadata(path, {**json.loads(original), field: value})
        run_case(artifact, f"mismatched dependency declaration {field}", b"", 1, args=args)
        path.write_bytes(original)

    path = bundle / "stdlib" / "manifest.json"
    original = path.read_bytes()
    manifest = json.loads(original)
    write_metadata(path, {**manifest, "dependencies": {**manifest["dependencies"], "syscalls": "40"}})
    run_case(artifact, "mismatched transitive dependency version", b"", 1, args=args)
    path.write_bytes(original)
    (bundle / "builtin").rename(work / "builtin")
    run_case(artifact, "missing explicit dependency despite real packages elsewhere", b"", 2, args=args)
    (work / "builtin").rename(bundle / "builtin")
    run_case(artifact, "restored explicit dependencies", b"", 0, args=args)

    # Preserve the trusted catalog and declarations while changing validated content.
    builtin = bundle / "builtin"
    for suffix in ("dump", "index.json"):
        shutil.copyfile(work / "builtin-snapshot" / f"contract_rules.{suffix}",
                        builtin / f"contract_rules.{suffix}")
    run_case(artifact, "valid catalog with changed builtin content", b"", 1, args=args)
    for suffix in ("dump", "index.json"):
        shutil.copyfile(PACKAGES / "builtin" / f"contract_rules.{suffix}",
                        builtin / f"contract_rules.{suffix}")
        shutil.copyfile(work / "syscalls-snapshot" / f"constants.{suffix}",
                        bundle / "syscalls" / f"constants.{suffix}")
    run_case(artifact, "valid catalog with changed syscalls content", b"", 1, args=args)
    for suffix in ("dump", "index.json"):
        shutil.copyfile(PACKAGES / "syscalls" / f"constants.{suffix}",
                        bundle / "syscalls" / f"constants.{suffix}")
        shutil.copyfile(work / "stdlib-bindings" / f"structure_bindings.{suffix}",
                        bundle / "stdlib" / f"structure_bindings.{suffix}")
    run_case(artifact, "valid catalog with changed stdlib binding", b"", 1, args=args)
    for suffix in ("dump", "index.json"):
        shutil.copyfile(PACKAGES / "stdlib" / f"structure_bindings.{suffix}",
                        bundle / "stdlib" / f"structure_bindings.{suffix}")
        shutil.copyfile(work / "stdlib-rule-change" / f"contract_rules.{suffix}",
                        bundle / "stdlib" / f"contract_rules.{suffix}")
    run_case(artifact, "valid catalog with changed stdlib rule", b"", 1, args=args)
    for suffix in ("dump", "index.json"):
        shutil.copyfile(PACKAGES / "stdlib" / f"contract_rules.{suffix}",
                        bundle / "stdlib" / f"contract_rules.{suffix}")
        shutil.copyfile(work / "stdlib-type-change" / f"structure_types.{suffix}",
                        bundle / "stdlib" / f"structure_types.{suffix}")
    run_case(artifact, "valid catalog with changed stdlib type", b"", 1, args=args)
    for suffix in ("dump", "index.json"):
        shutil.copyfile(PACKAGES / "stdlib" / f"structure_types.{suffix}",
                        bundle / "stdlib" / f"structure_types.{suffix}")
        shutil.copyfile(work / "stdlib-run-change" / f"verification_runs.{suffix}",
                        bundle / "stdlib" / f"verification_runs.{suffix}")
    run_case(artifact, "valid catalog with changed stdlib verification record", b"", 1, args=args)


def bundled_fields_row(package, implementation):
    functions = json.loads((package / "functions.json").read_bytes())
    function, = (row for row in functions if row["implHash"] == implementation)
    signature, = (row for row in json.loads((package / "function_signatures.json").read_bytes())
                  if row["functionSignatureHash"] == function["functionSignatureHash"])
    function_values = tuple(function[key].encode("utf-8") for key in TYPED_FIELDS["functions"])
    signature_values = tuple(signature[key].encode("utf-8") for key in TYPED_FIELDS["function_signatures"])
    return function, field_bytes((*function_values, *signature_values))


def check_bundle_fields(artifact, kernel, work):
    """Exercise private projector code from the actual v14 compiler package."""
    projector = "460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db"
    launch = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
    bundle = work / "projector-bundle"
    roles = ("builtin", "syscalls", "darwin_io", "stdlib", "bootstrap_scalar")
    packages = {role: bundle / role for role in roles}
    for role, package in packages.items():
        shutil.copytree(kernel if role == "bootstrap_scalar" else PACKAGES / role, package)

    def catalog_entry(role):
        return {"path": role, "snapshot_id":
                json.loads((packages[role] / "package.json").read_bytes())["snapshot_id"]}

    index = {"profile": "llmlang.stage0.linux-x86_64.v1", "package": catalog_entry("bootstrap_scalar"),
             "dependencies": [catalog_entry(role) for role in roles[:-1]]}
    write_metadata(bundle / "stage0-bundle.json", index)
    root = index["package"]["snapshot_id"]
    assert root == "fce4c37a84e6e462686aa786e99f33c7ed8bdeb622ea5da561ae46ce282d6e2d"
    bindings = json.loads((kernel / "bindings.json").read_bytes())
    assert projector not in {row["implHash"] for row in bindings}
    implementations = {
        "builtin": json.loads((packages["builtin"] / "functions.json").read_bytes())[0]["implHash"],
        "syscalls": json.loads((packages["syscalls"] / "functions.json").read_bytes())[0]["implHash"],
        "stdlib": "c5a8150dd3cedc57b118bd05ccf800ddfbe32a73f5aff0b76f18ae68eb35d7ac",
        "bootstrap_scalar": projector,
    }
    prefix = ("bundle-fields", bundle, root)

    def expect_fields(role, implementation):
        function, expected = bundled_fields_row(packages[role], implementation)
        args = (*prefix, role, implementation, function["providedContractHash"], function["functionSignatureHash"])
        run_case(artifact, f"checked {role} implementation fields", b"", 0, expected, args=args)
        return args

    for role, implementation in implementations.items():
        expect_fields(role, implementation)
    launch_args = expect_fields("bootstrap_scalar", launch)
    args = expect_fields("bootstrap_scalar", projector)

    for position, value in ((2, "0" * 64), (3, "../bootstrap_scalar"), (4, "0" * 64),
                            (5, "0" * 64), (6, "0" * 64)):
        changed = (*args[:position], value, *args[position + 1:])
        run_case(artifact, f"wrong bundle-fields argument {position}", b"", 1, args=changed)
    run_case(artifact, "incomplete bundle field request", b"", 1, args=args[:-1])
    run_case(artifact, "internal implementation export requires explicit bundle", b"", 1,
             args=("implementation-fields", kernel, root, *args[4:]))

    # A nonselected dependency must pass before the selected root emits.
    path = packages["stdlib"] / "constants.index.json"
    original = path.read_bytes()
    changed = json.loads(original)
    changed[next(iter(changed))] += 1
    path.write_bytes(index_bytes(changed))
    run_case(artifact, "nonselected dependency with wrong index offset", b"", 1, args=args)
    path.write_bytes(original)

    # The catalog pin cannot authenticate a changed, locally rehashed projector.
    package = packages["bootstrap_scalar"]
    table = "functions"
    dump = package / f"{table}.dump"
    original_dump = dump.read_bytes()
    original_index = (package / f"{table}.index.json").read_bytes()
    records = frames(original_dump)
    functions = sorted(json.loads((package / f"{table}.json").read_bytes()), key=lambda row: row["implHash"])
    selected = next(i for i, row in enumerate(functions) if row["implHash"] == projector)
    modified = {**functions[selected], "canonicalBody": functions[selected]["canonicalBody"] + "\n"}
    values = tuple(modified[field].encode("utf-8") for field in TYPED_FIELDS[table])
    wire = b"".join(protobuf_field(tag, value) for tag, value in zip((2, 4, 5, 6, 7, 8), values, strict=True))
    records[selected] = typed_dump(wire, table, values)[len(MAGIC):]
    replace_table(package, table, records)
    run_case(artifact, "rehashed projector cannot match the pinned root snapshot", b"", 1, args=args)
    role = "builtin"
    function, _ = bundled_fields_row(packages[role], implementations[role])
    run_case(artifact, "nonselected changed root prevents dependency export", b"", 1,
             args=(*prefix, role, implementations[role], function["providedContractHash"], function["functionSignatureHash"]))
    dump.write_bytes(original_dump)
    (package / f"{table}.index.json").write_bytes(original_index)
    expect_fields("bootstrap_scalar", projector)
    return launch_args


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("extra", type=Path, nargs="*")
    parser.add_argument("--projector-package", type=Path)
    parser.add_argument("--reference-stdlib", type=Path,
                        help="archived package for the legacy release-specific reader commands")
    args = parser.parse_args()
    executable = args.server.resolve(strict=True)
    extra = [path.resolve(strict=True) for path in args.extra]
    extra_dumps = [path for path in extra if path.is_file()]
    extra_packages = [path for path in extra if path.is_dir()]
    with tempfile.TemporaryDirectory() as directory:
        try:
            with server(executable, Path(directory) / "state") as client:
                system = {}
                for dependency in ("builtin", "syscalls", "darwin_io", "stdlib"):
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
                check_package(built["artifact"], snapshot, PACKAGE)
                check_typed(built["artifact"], observer, client, system["stdlib"], PACKAGES / "stdlib")
                check_builtin_snapshot(built["artifact"], client, system["builtin"], Path(directory))
                check_syscalls_snapshot(built["artifact"], system["syscalls"]["snapshot_id"], Path(directory))
                if args.reference_stdlib:
                    reference = args.reference_stdlib.resolve(strict=True)
                    ref = client.call("import_package", {"path": str(reference)})
                    for check in (check_stdlib_bindings, check_stdlib_records,
                                  check_stdlib_structures, check_stdlib_verification):
                        check(built["artifact"], reference, ref["snapshot_id"], Path(directory))
                    stdlib_program = snapshot_projection(client, ref, reference)
                    check_stdlib_snapshot(built["artifact"], reference, ref["snapshot_id"],
                                          Path(directory), stdlib_program)
                for package in extra_packages:
                    imported = client.call("import_package", {"path": str(package)})
                    check_typed(built["artifact"], observer, client, imported, package)
                    check_package(built["artifact"], imported, package)
                    check_selected_binding(built["artifact"], client, imported, package, Path(directory))
                    check_snapshot(built["artifact"], client, imported, package, Path(directory))
                    if package.name == "bootstrap_scalar":
                        check_kernel_catalog(built["artifact"], imported, package, system, Path(directory))
                check_selected_binding(built["artifact"], client, snapshot, PACKAGE, Path(directory))
                check_snapshot(built["artifact"], client, snapshot, PACKAGE, Path(directory))
                check_package_edges(built["artifact"], Path(directory))
                check_typed_edges(built["artifact"], observer)
                check_index_edges(built["artifact"], Path(directory))
                if args.projector_package:
                    package = args.projector_package.resolve(strict=True)
                    projector = client.call("import_package", {"path": str(package)})
                    program = snapshot_projection(client, projector, package)
                    assert snapshot_hash(program) == projector["snapshot_id"]
                    check_bundle_fields(built["artifact"], package, Path(directory))
        finally:
            shutdown_suite_daemons()
    print("bootstrap_spg_framing_e2e: passed")


if __name__ == "__main__":
    main()
