"""Verify deployed SPG frames and independently exercise candidate index-v1."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import ctypes
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory

import google.protobuf
from google.protobuf import descriptor_pb2, descriptor_pool, message_factory
from google.protobuf.json_format import MessageToDict

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTO = ROOT / "draft/build/library/proto/spg.proto"
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from exact_construction_target import check_exact_construction
from mcp_e2e import shutdown_suite_daemons

BASELINE = "d4576b960dab0d2fe321d50ad4f5512f2fc56f10"
DUMP_MAGIC = b"LLSPG\x0b\r\n"
HEADER = struct.Struct("<4sIQ")
ENTRY = struct.Struct("<32sQ")
FRAME = struct.Struct("<II32s")
MAX_INDEX = (2**64 - 1 - HEADER.size) // ENTRY.size
TABLES = {
    "bindings": "BindingRecord", "constants": "ConstantRecord", "contract_rules": "ContractRuleRecord",
    "contracts": "ContractRecord", "exports": "ExportRecord", "function_signatures": "FunctionSignatureRecord",
    "functions": "FunctionRecord", "imports": "ImportRecord", "interfaces": "InterfaceRecord",
    "structure_bindings": "StructureBindingRecord", "structures": "StructureRecord",
    "structure_layouts": "StructureLayoutRecord", "structure_types": "StructureTypeRecord",
    "verification_obligations": "VerificationObligationRecord", "verification_runs": "VerificationRunRecord",
    "versions": "VersionRecord",
}
LZ4 = ctypes.CDLL("liblz4.so.1")
LZ4.LZ4_decompress_safe.argtypes = (ctypes.c_char_p, ctypes.c_void_p, ctypes.c_int, ctypes.c_int)
LZ4.LZ4_decompress_safe.restype = ctypes.c_int


def digest(data):
    return sha256(data).hexdigest()


def logical_hash(key, row):
    """Compute the exact logical row hash independently of physical encoding."""
    wire = json.dumps({"key": key, "content": row}, sort_keys=True, separators=(",", ":"),
                      ensure_ascii=False).encode()
    return sha256(b"llmlang-spg-content/v1\0" + wire).digest()


def frame(fd, offset, end):
    """Fetch a single frame by an exact positional read and verify the lengths."""
    if offset < len(DUMP_MAGIC) or end - offset < FRAME.size:
        raise ValueError("frame header outside the dump")
    compressed, size, key = FRAME.unpack(os.pread(fd, FRAME.size, offset))
    start = offset + FRAME.size
    if size > 1 << 20 or compressed > (1 << 20) + (1 << 20) // 255 + 16 or compressed > end - start:
        raise ValueError("frame payload outside the admitted bounds")
    blob = os.pread(fd, compressed, start)
    output = ctypes.create_string_buffer(size)
    if LZ4.LZ4_decompress_safe(blob, output, len(blob), size) != size:
        raise ValueError("invalid LZ4 block")
    return key, output.raw, start + compressed


def message(schema, profile, table):
    """Select the schema-declared message type for one table and profile."""
    name = TABLES[table]
    if profile == "v16" and table in ("structure_bindings", "structures", "structure_layouts", "structure_types"):
        name = "Exact" + name
    if profile == "v17" and table == "functions":
        name += "V17"
    return message_factory.GetMessageClass(schema.FindMessageTypeByName(f"llmlang.spg.storage.v7.{name}"))


def encode_index(entries):
    """Write one fixed-width header followed by sorted Content Hash entries."""
    return HEADER.pack(b"LLIX", 1, len(entries)) + b"".join(ENTRY.pack(key, offset) for key, offset in entries)


def header(fd):
    """Validate the index envelope before record arithmetic or lookup."""
    raw = os.pread(fd, HEADER.size, 0)
    if len(raw) != HEADER.size:
        raise ValueError("missing header")
    magic, version, count = HEADER.unpack(raw)
    if magic != b"LLIX" or version != 1 or count > MAX_INDEX:
        raise ValueError("invalid index envelope")
    if os.fstat(fd).st_size != HEADER.size + ENTRY.size * count:
        raise ValueError("index length does not match count")
    return count


def lookup(fd, key):
    """Perform binary search on a previously validated immutable index."""
    low, high, operations = 0, header(fd), 0
    while low < high:
        mid = (low + high) // 2
        found, offset = ENTRY.unpack(os.pread(fd, ENTRY.size, HEADER.size + mid * ENTRY.size))
        operations += 1
        if key == found:
            return offset, operations
        if key < found:
            high = mid
        else:
            low = mid + 1
    return None, operations


def validate(path, expected):
    """Match ordered unique entries to every verified companion frame."""
    with path.open("rb") as file:
        count = header(file.fileno())
        if count != len(expected):
            raise ValueError("index count differs from frame count")
        previous, offsets = b"", set()
        file.seek(HEADER.size)
        for key, offset in expected:
            actual_key, actual_offset = ENTRY.unpack(file.read(ENTRY.size))
            if actual_key <= previous or actual_offset in offsets:
                raise ValueError("duplicate or unsorted index entry")
            if (actual_key, actual_offset) != (key, offset):
                raise ValueError("index does not describe the selected dump")
            previous = actual_key
            offsets.add(actual_offset)


def search_index(path, lookup_requests, dump_path, end):
    """Compare parallel exact lookups with full decode under the same generation."""
    with path.open("rb") as index, dump_path.open("rb") as dump:
        def check(item):
            key, wanted, raw = item
            located, count = lookup(index.fileno(), key)
            assert located == wanted
            found, data, _ = frame(dump.fileno(), located, end)
            assert (found, data) == (key, raw)
            return count

        with ThreadPoolExecutor(max_workers=4) as pool:
            checks = list(pool.map(check, lookup_requests))
        assert lookup(index.fileno(), b"\xff" * 32)[0] is None
    return max(checks, default=0)


def table_check(schema, profile, source, roundtrip, table, rows, scratch):
    """Cross-check native and independent frame, row, index, and range readers."""
    suffix = f"{table}.dump"
    source_dump = source / suffix
    rebuilt = roundtrip / f"{table}.index.json"
    original_index = source / rebuilt.name
    assert source_dump.read_bytes() == (roundtrip / suffix).read_bytes()
    assert original_index.read_bytes() == rebuilt.read_bytes()
    text_rows = json.loads((roundtrip / f"{table}.json").read_bytes())
    assert len(rows) == len(text_rows)
    descriptor = message(schema, profile, table)
    requests = []
    with source_dump.open("rb") as file:
        end = source_dump.stat().st_size
        assert file.read(len(DUMP_MAGIC)) == DUMP_MAGIC
        offset = len(DUMP_MAGIC)
        for (key, row), wire_row in zip(sorted(rows.items()), text_rows, strict=True):
            found, data, next_offset = frame(file.fileno(), offset, end)
            parsed = descriptor.FromString(data)
            assert parsed.SerializeToString(deterministic=True) == data
            assert MessageToDict(parsed) == wire_row, (profile, table, MessageToDict(parsed), wire_row)
            assert logical_hash(key, row) == found
            requests.append((found, offset, data))
            offset = next_offset
        assert offset == end
    pairs = sorted((key, offset) for key, offset, _ in requests)
    assert dict((key.hex(), offset) for key, offset in pairs) == json.loads(rebuilt.read_bytes())
    idx = scratch / f"{profile}-{table}.index.bin"
    idx.write_bytes(encode_index(pairs))
    validate(idx, pairs)
    operations = search_index(idx, requests, source_dump, end)
    return {
        "count": len(rows), "protobuf_type": descriptor.DESCRIPTOR.full_name,
        "dump_sha256": digest(source_dump.read_bytes()), "old_index_sha256": digest(rebuilt.read_bytes()),
        "candidate_sha256": digest(idx.read_bytes()), "max_lookup_entries": operations,
    }


def synthetic(native, scratch):
    """Cross-check two encoders and exact boundary cases without large wire dumps."""
    sizes = []
    for count in (0, 1, 1_000_000):
        rust = scratch / f"rust-{count}.bin"
        py = scratch / f"python-{count}.bin"
        subprocess.run([native, "index", str(count), rust], check=True, timeout=30)
        with py.open("wb") as output:
            output.write(HEADER.pack(b"LLIX", 1, count))
            for i in range(count):
                output.write(ENTRY.pack(i.to_bytes(32, "big"), 8 + (count - i) * 41))
        a, b = (digest(path.read_bytes()) for path in (rust, py))
        assert a == b
        with py.open("rb") as file:
            checked = []
            for item in sorted({0, count // 2, max(0, count - 1), count}):
                offset, reads = lookup(file.fileno(), item.to_bytes(32, "big"))
                assert reads <= count.bit_length()
                assert offset == (8 + (count - item) * 41 if item < count else None)
                checked.append([item, offset, reads])
        sizes.append({"count": count, "sha256": a, "bytes": py.stat().st_size, "lookups": checked})

    a, b = (i.to_bytes(32, "big") for i in (1, 2))
    pairs = [(a, 49), (b, 8)]
    good = encode_index(pairs)
    controls = {
        "magic": b"XLIX" + good[4:], "version": HEADER.pack(b"LLIX", 2, 2) + good[HEADER.size:],
        "overflow": HEADER.pack(b"LLIX", 1, 2**64 - 1), "partial-header": good[:8],
        "truncated": good[:-1], "trailer": good + b"z",
        "out-of-order": encode_index(pairs[::-1]), "duplicate-hash": encode_index([(a, 49), (a, 8)]),
        "duplicate-offset": encode_index([(a, 49), (b, 49)]),
        "wrong-frame-boundary": encode_index([(a, 48), (b, 8)]),
        "wrong-frame-hash": encode_index([(a, 8), (b, 49)]),
        "missing-entry": encode_index(pairs[:1]),
    }
    errors = {}
    for name, wire in controls.items():
        path = scratch / f"{name}.bin"
        path.write_bytes(wire)
        try:
            validate(path, pairs)
        except ValueError as error:
            errors[name] = str(error)
        else:
            raise AssertionError(name)

    distant = (1 << 32) + 17
    sparse = scratch / "sparse.dump"
    index = scratch / "sparse.index.bin"
    raw = b"x"
    with sparse.open("wb") as output:
        output.write(DUMP_MAGIC)
        output.seek(distant)
        output.write(FRAME.pack(2, 1, a) + b"\x10x")  # A one-literal LZ4 block.
    index.write_bytes(encode_index([(a, distant)]))
    validate(index, [(a, distant)])
    reads = search_index(index, [(a, distant, raw)], sparse, sparse.stat().st_size)
    return {"encoders": sizes, "refusals": errors, "sparse_lookup": {"offset": distant, "reads": reads}}


def load_proto(protoc, target):
    """Use the pinned schema descriptor with the independent Python runtime."""
    path = target / "storage.desc"
    subprocess.run([protoc, f"--proto_path={PROTO.parent}", f"--descriptor_set_out={path}", PROTO],
                   check=True, timeout=30)
    descriptors = descriptor_pb2.FileDescriptorSet.FromString(path.read_bytes())
    pool = descriptor_pool.DescriptorPool()
    for descriptor in descriptors.file:
        pool.Add(descriptor)
    return pool


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("native", "server", "protoc"):
        parser.add_argument(f"--{option}", required=True, type=lambda s: Path(s).absolute())
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    args = parser.parse_args()
    with TemporaryDirectory(dir=args.scratch, prefix="llmlang-repo-range-") as work:
        work = Path(work)
        schema = load_proto(args.protoc, work)
        native_stage = work / "v16-work"
        native_stage.mkdir()
        try:
            check_exact_construction(args.server, native_stage)
        finally:
            shutdown_suite_daemons()
        version16, = (native_stage / "exact-constructor-author" / "packages").glob("*/*/manifest.json")
        paths = {"v15": ROOT / "draft/packages/builtin", "v16": version16.parent,
                 "v17": ROOT / "draft/packages/darwin_io"}
        evidence = {}
        for profile, source in paths.items():
            output = work / f"{profile}-roundtrip"
            manifest = json.loads((source / "manifest.json").read_bytes())
            assert manifest["profile"] == f"llmlang.spg.tables.{profile}"
            data = json.loads(subprocess.check_output([args.native, "replay", source, output], timeout=40))
            assert (source / "manifest.json").read_bytes() == (output / "manifest.json").read_bytes()
            evidence[profile] = {"graph_objects": data["objects"], "language_version": manifest["language_version"],
                                 "cached_without_dump": data["cached_without_dump"],
                                 "warm_graph_without_dump": data["warm_graph_without_dump"],
                                 "warm_graph_required_dump": data["warm_graph_required_dump"],
                                 "tables": {table: table_check(schema, profile, source, output, table, rows, work)
                                            for table, rows in data["tables"].items()}}
        print(json.dumps({
            "schema": "llmlang-spg-repository-range/1", "baseline": BASELINE,
            "host": {"python": platform.python_version(), "machine": platform.machine(),
                     "kernel": platform.release(), "protobuf": google.protobuf.__version__,
                     "lz4": LZ4.LZ4_versionNumber()},
            "sources": {path.name: digest(path.read_bytes()) for path in (Path(__file__), HERE / "native.rs", PROTO)},
            "protoc": subprocess.check_output([args.protoc, "--version"], text=True).strip(),
            "server_sha256": digest(args.server.read_bytes()), "native_probe_sha256": digest(args.native.read_bytes()),
            "profiles": evidence, "candidate_index": synthetic(args.native, work),
        }, indent=2))


if __name__ == "__main__":
    main()
