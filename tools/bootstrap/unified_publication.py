"""Authenticate the v15 portable-module publications used by the unified verifier."""

from base64 import b64encode
from hashlib import sha256
import json
import re
import struct
from tempfile import TemporaryDirectory
from pathlib import Path

from bootstrap import hello_stage_cycle as cycle, hello_world_fields as hello
from bootstrap_conformance import require

LANGUAGE = "2.5.8.1.1"
DEPENDENCIES = {"builtin": "0.4.32", "stdlib": "0.9.41"}
REGISTRY = "455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6"
MAGIC = b"LLSPG\x0b\r\n"
WIRE_MAX = 1 << 20
EMPTY = ("constants", "contract_rules", "exports", "structure_bindings", "structure_layouts", "structure_types", "structures")

# The portable publication has one function and one selected portable binding.
# The remaining nonempty tables are the server's verification records.
SCHEMAS = {
    "bindings": {2: "version_hash", 3: "interface_hash", 4: "impl_hash", 6: "arch", 7: "os"},
    "contracts": {2: "contract_hash", 3: "contract_kind"},
    "functions": {2: "impl_hash", 4: "canonical_body", 5: "provided_contract_hash",
                  6: "function_signature_hash", 7: "arch", 8: "os"},
    "function_signatures": {1: "function_signature_hash", 2: "function_signature_content"},
    "interfaces": {2: "interface_hash", 3: "name", 4: "public_contract_hash"},
    "verification_obligations": {2: "obligation_hash", 3: "kind", 4: "caller_impl_hash", 5: "callee_impl_hash",
                                 6: "struct_impl_hash", 7: "public_contract_hash", 8: "caller_required_contract_hash",
                                 9: "verification_context_hash"},
    "verification_runs": {2: "run_id", 3: "obligation_hash", 4: "status", 5: "toolchain_digest", 7: "checked_at",
                          8: "certificate"},
    "versions": {2: "version_hash", 3: "version", 4: "binding_hash"},
}


def json_bytes(value, *, ordered=False):
    return json.dumps(value, sort_keys=ordered, ensure_ascii=False, separators=(",", ":")).encode()


def content_hash(key, row):
    return sha256(b"llmlang-spg-content/v1\0" + json_bytes({"content": row, "key": key}, ordered=True)).hexdigest()


def strict_json(path):
    require(path.is_file() and not path.is_symlink() and path.stat().st_size <= 16 << 20,
            f"{path.name}: invalid SPG metadata file")

    def unique(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), f"{path.name}: duplicate key")
        return result

    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def wire_bytes(raw):
    offset, previous, result = 0, 0, {}
    while offset < len(raw):
        marker = offset
        tag, offset = cycle.varint(raw, offset)
        require((tag & 7) == 2 and tag >> 3 > previous and offset - marker == 1,
                "unsupported or unordered SPG protobuf field")
        marker = offset
        count, offset = cycle.varint(raw, offset)
        require(offset + count <= len(raw) and offset - marker == (count.bit_length() + 6) // 7 + (count == 0),
                "invalid or noncanonical SPG protobuf length")
        previous = tag >> 3
        result[previous] = raw[offset:offset + count]
        offset += count
    return result


def logical_row(table, wire):
    schema = SCHEMAS[table]
    require(wire.keys() <= schema.keys(), f"{table}: unsupported wire field")
    if table == "verification_obligations":
        require({2, 3, 4, 9} <= wire.keys(), f"{table}: missing required wire field")
    elif table == "verification_runs":
        require(wire.keys() >= schema.keys() - {8}, f"{table}: missing required wire field")
    else:
        require(wire.keys() == schema.keys(), f"{table}: missing required wire field")
    row = {schema[tag]: data.decode() for tag, data in wire.items() if schema[tag] != "certificate"}
    if table == "contracts":
        row.update(review_records=[], user_request_texts=[])
    if table == "verification_runs" and 8 in wire:
        certificate = wire_bytes(wire[8])
        require(certificate.keys() == {1, 2}, "invalid verification certificate container")
        row["certificate"] = {"format": certificate[1].decode(), "payload": b64encode(certificate[2]).decode()}
    if table == "bindings":
        key = ":".join(row[field] for field in ("version_hash", "interface_hash", "arch", "os"))
    else:
        key = row[next(iter(schema.values()))]
    return key, row


def load_table(package, table, scratch):
    path = package / f"{table}.dump"
    require(path.is_file() and not path.is_symlink() and path.stat().st_size <= 16 << 20,
            f"{table}: invalid SPG dump")
    data = path.read_bytes()
    require(data.startswith(MAGIC), f"{table}: wrong dump header")
    index = strict_json(package / f"{table}.index.json")
    if table in EMPTY:
        require(data == MAGIC and index == {}, f"{table}: expected the portable profile's empty table")
        return {}
    offset, rows, projected_index, previous = len(MAGIC), {}, {}, ""
    while offset < len(data):
        require(len(data) - offset >= 40, f"{table}: truncated frame header")
        packed, raw_size = struct.unpack_from("<II", data, offset)
        end = offset + 40 + packed
        require(0 < raw_size <= WIRE_MAX and 0 < packed <= WIRE_MAX + WIRE_MAX // 255 + 16 and end <= len(data),
                f"{table}: invalid frame length")
        scratch.write_bytes(MAGIC + data[offset:end])
        raw = cycle.raw_record(scratch, raw_limit=WIRE_MAX + 1)
        key, row = logical_row(table, wire_bytes(raw))
        expected = content_hash(key, row)
        require(key > previous and expected == data[offset + 8:offset + 40].hex() and expected not in projected_index,
                f"{table}: unordered key or record hash mismatch")
        projected_index[expected] = offset
        rows[key] = row
        previous, offset = key, end
    require(type(index) is dict and all(type(value) is int for value in index.values()) and
            index == projected_index, f"{table}: index does not describe dump")
    return rows


def authenticate(package, profile, expected_body):
    """Return a compiler row and selectors derived from the supplied publication."""
    package = package.resolve(strict=True)
    manifest = {"language_version": LANGUAGE, "language_component_registry_digest": REGISTRY,
                "dependencies": DEPENDENCIES}
    metadata = strict_json(package / "package.json")
    require(isinstance(metadata, dict) and set(metadata) == {"name", "selection", "snapshot_id"}
            and metadata["name"] == profile and metadata["selection"] == {"version": "1", "entry_point": None}
            and isinstance(metadata["snapshot_id"], str) and re.fullmatch("[a-f0-9]{64}", metadata["snapshot_id"]),
            f"{profile}: unexpected package declaration")
    require(strict_json(package / "manifest.json") == {"profile": "llmlang.spg.tables.v15", **manifest},
            f"{profile}: wrong portable dependency manifest")
    tables = tuple(sorted((*SCHEMAS, *EMPTY)))
    require({p.name for p in package.glob("*.dump")} == {f"{table}.dump" for table in tables}
            and {p.name for p in package.glob("*.index.json")} == {f"{table}.index.json" for table in tables},
            f"{profile}: authoritative table set differs")
    with TemporaryDirectory() as temp:
        scratch = Path(temp) / "record.dump"
        decoded = {table: load_table(package, table, scratch) for table in tables}
    for table in ("bindings", "contracts", "functions", "function_signatures", "interfaces", "versions"):
        require(len(decoded[table]) == 1, f"{table}: expected exactly one portable selector row")
    implementation, function = next(iter(decoded["functions"].items()))
    signature, signature_row = next(iter(decoded["function_signatures"].items()))
    contract = hello.PLAIN
    require(signature_row["function_signature_content"] == cycle.SIGNATURE and signature == sha256(
        f"llmlang-function-signature/v2\0{LANGUAGE}\0sha256:{REGISTRY}\0{cycle.SIGNATURE}".encode()).hexdigest(),
        "unexpected portable signature identity")
    require(function == {"impl_hash": implementation, "canonical_body": expected_body,
                         "provided_contract_hash": contract, "function_signature_hash": signature,
                         "arch": "", "os": ""}, "portable publication body or function selection differs from source")
    typed = {"parameters": [{"name": "input", "type": "ByteSlice"}], "result": "ByteVec"}
    require(implementation == content_hash("llmlang-server-implementation-v1",
            {"signature": typed, "body": expected_body, "provided_contract_hash": contract}),
            "portable implementation identity differs")
    require(decoded["contracts"] == {contract: {"contract_hash": contract, "contract_kind": "function",
                                                "review_records": [], "user_request_texts": []}},
            "unexpected portable contract row")
    interface_name = profile + ".project"
    interface_id = content_hash("llmlang-server-interface-v1", {"name": interface_name, "public_contract_hash": contract})
    require(decoded["interfaces"] == {interface_id: {"interface_hash": interface_id, "name": interface_name,
                                                      "public_contract_hash": contract}},
            "unexpected portable interface row")
    version_id = content_hash("llmlang-server-version-v1", {"version": "1"})
    binding = {"version_hash": version_id, "interface_hash": interface_id,
               "impl_hash": implementation, "arch": "", "os": ""}
    require(decoded["bindings"] == {f"{version_id}:{interface_id}::": binding}, "unexpected portable binding row")
    binding_hash = content_hash("llmlang-server-bindings-v4", {"bindings": [binding], "structure_bindings": []})
    require(decoded["versions"] == {version_id: {"version_hash": version_id, "version": "1", "binding_hash": binding_hash}},
            "unexpected portable version row")
    # The full snapshot binds the current verification records without using their verdicts.
    logical_tables = {table: {key: dict(sorted(row.items())) for key, row in rows.items()}
                      for table, rows in decoded.items() if rows or table not in ("constants", "exports")}
    for row in logical_tables["verification_runs"].values():
        if "certificate" in row:
            row["certificate"] = dict(sorted(row["certificate"].items()))
    program = {"name": profile, "selection": {"version": "1", "entry_point": None},
               "manifest": manifest, "tables": logical_tables}
    snapshot = sha256(json_bytes(["llmlang-server-snapshot/v1", program])).hexdigest()
    require(snapshot == metadata["snapshot_id"], "portable publication snapshot differs from authenticated tables")
    values = (implementation, expected_body, contract, signature, "", "", signature, cycle.SIGNATURE)
    encoded = [value.encode() for value in values]
    frame = b"".join(struct.pack("<I", len(value)) + value for value in encoded)
    return snapshot, implementation, contract, signature, frame
