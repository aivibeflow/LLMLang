"""Stage Linux UAPI stat layout and check unbound File and SQLite restoration."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest


# Native LP64 branch of Linux arch/x86/include/uapi/asm/stat.h at
# adc218676eef25575469234709c2d87185ca223a, including the final C array.
ABI = {"abi": "linux-x86_64-sysv", "version": 1}
RECORD = "syscalls.Stat"
FIELDS = [
    ("st_dev", "U64"), ("st_ino", "U64"), ("st_nlink", "U64"),
    ("st_mode", "U32"), ("st_uid", "U32"), ("st_gid", "U32"), ("__pad0", "U32"),
    ("st_rdev", "U64"), ("st_size", "I64"), ("st_blksize", "I64"), ("st_blocks", "I64"),
    ("st_atime", "U64"), ("st_atime_nsec", "U64"),
    ("st_mtime", "U64"), ("st_mtime_nsec", "U64"),
    ("st_ctime", "U64"), ("st_ctime_nsec", "U64"),
    ("__unused", {"fixed_array": {"element": "I64", "length": 3}}),
]
OFFSETS = [0, 8, 16, 24, 28, 32, 36, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112, 120]
BINDING_REFUSAL = "unified exact structure selection requires local stdlib.File or linux_net.SockaddrIn"


def declaration(identifier="stat", name=RECORD, fields=FIELDS):
    return {
        "op": "put_structure", "id": identifier, "name": name,
        "parents": [], "copy_policy": "copyable",
        "fields": [{"name": field, "type": kind} for field, kind in fields],
    }


def identities():
    logical = {key: value for key, value in declaration().items() if key not in ("op", "id")}
    shape = digest("llmlang-structure-shape/v2", ["struct", [kind for _, kind in FIELDS]])
    record = digest("llmlang-structure-declaration/v2", [logical])
    geometry = {"field_offsets": OFFSETS, "size": 144, "alignment": 8,
                "internal_padding": [], "trailing_padding": 0, "array_stride": 144}
    layout = digest("llmlang-structure-layout/v2", [record, ABI, geometry])
    exact_type = digest("llmlang-structure-type/v3", [layout])
    return {"stat": record, "layout": layout, "type": exact_type}, shape


def snapshot(client, workspace):
    selector = {"workspace_id": workspace["workspace_id"]}
    return (
        client.call("inspect_workspace", selector),
        client.call("inspect_spg", {**selector, "mode": "raw"}),
        client.call("inspect_spg", {})["packages"],
    )


def check_rows(inspection, expected, shape):
    tables = inspection["tables"]
    record, layout, exact_type = (expected[name] for name in ("stat", "layout", "type"))
    wire_fields = [{"name": name, "kind": {"scalar": kind}} for name, kind in FIELDS[:-1]]
    wire_fields.append({"name": "__unused", "kind": {"fixedArray": {"element": "I64", "length": "3"}}})
    assert tables["structures"] == {record: {
        "structImplHash": record, "identityHash": shape,
        "canonicalDeclaration": {"name": RECORD, "copyPolicy": "copyable", "fields": wire_fields},
    }}, tables["structures"]
    assert tables["structure_layouts"] == {layout: {
        "layoutHash": layout, "structImplHash": record,
        "targetAbiProfile": {"abi": ABI["abi"], "version": "1"},
        "layoutDescriptor": {"size": "144", "alignment": "8", "arrayStride": "144",
                             "trailingPadding": "0", "fieldOffsets": list(map(str, OFFSETS))},
    }}, tables["structure_layouts"]
    assert tables["structure_types"] == {exact_type: {"typeHash": exact_type, "layoutHash": layout}}, tables
    for table in ("imports", "functions", "structure_bindings", "verification_obligations"):
        assert tables[table] == {}, table


def exercise(binary, state, backend):
    expected, shape = identities()
    with session(binary, state, backend, shutdown_timeout=45) as client:
        workspace = create(client, "syscalls")
        workspace = apply(client, workspace, "linux-stat-layout", [
            declaration(),
            {"op": "put_structure_layout", "id": "layout", "structure": local("stat"),
             "target_abi_profile": ABI, "fields": []},
            {"op": "put_structure_type", "id": "type", "layout": local("layout")},
        ])
        assert workspace["identities"] == expected, workspace
        staged = snapshot(client, workspace)
        assert staged[2] == [], staged[2]
        check_rows(staged[1], expected, shape)

    # Reuse only the state directory. The original server process has exited.
    with session(binary, state, backend, shutdown_timeout=45) as client:
        assert snapshot(client, workspace) == staged
        invalid_fields = FIELDS[:-1] + [("__unused", {"fixed_array": {"element": "I64", "length": 0}})]
        malformed = apply(client, workspace, "zero-length-array", [
            declaration("malformed", "syscalls.Malformed", invalid_fields),
        ], succeeds=False)
        assert malformed["code"] == "ValidationFailed", malformed
        assert "fixed structure array has zero or unrepresentable extent" in malformed["message"], malformed
        assert snapshot(client, workspace) == staged

        binding = apply(client, workspace, "refuse-native-type-binding", [
            declaration("rollback", "syscalls.RollbackProbe", [("word", "I64")]),
            {"op": "bind_structure_type", "name": RECORD, "target_abi_profile": ABI,
             "chosen_type": expected["type"], "expected_type": None},
        ], succeeds=False)
        assert (binding["code"], binding["message"]) == ("InvalidArguments", BINDING_REFUSAL), binding
        assert snapshot(client, workspace) == staged

        # The normal publication gate does not provide a record-only package export.
        publication = client.call("commit_workspace", scope(workspace), succeeds=False)
        assert (publication["code"], publication["message"]) == (
            "ValidationFailed", "package must select an export or entry point",
        ), publication
        assert snapshot(client, workspace) == staged
    return staged[1]["tables"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="conformance daemon with fixed scalar array members")
    args = parser.parse_args()
    server = args.server.resolve(strict=True)
    with TemporaryDirectory(prefix="llmlang-linux-stat-layout-") as directory:
        work = Path(directory)
        file_tables = exercise(server, work / "file", "file")
        sqlite_tables = exercise(server, work / "sqlite", "sqlite")
    assert file_tables == sqlite_tables
    print(json.dumps({"backends": ["file", "sqlite"], "shape": identities()[1], **identities()[0]}, sort_keys=True))
