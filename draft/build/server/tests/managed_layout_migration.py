"""Compare migrated balance-transfer declarations and layouts through MCP."""

import argparse
from copy import deepcopy
import json
from pathlib import Path
import runpy
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import apply_request, local, read_object, scope, server
import run_timing


PACKAGE = "managed_balance_transfer"
EXACT_EDITION = "2.5.9.1.1"
TARGET = {"abi": "linux-x86_64-sysv", "version": 1}
RECORDS = ("Account", "Journal", "Ledger", "TransferResult",
           "GuardedAccount", "GuardedJournal", "GuardedLedger")
C_SCALARS = {"I32": "int32_t", "I64": "int64_t", "U64": "uint64_t"}


def imported_object(client, snapshot, table, pin):
    uri = f"llmlang://snapshot/{snapshot}/object/{table}/{pin}"
    return read_object(client, uri)["row"]


def structure_shapes(declarations):
    names = {pin: row["name"].split(".")[-1] for pin, row in declarations.items()}
    shapes = {}
    for pin, row in declarations.items():
        assert row["name"] == f"{PACKAGE}.{names[pin]}" and row["copy_policy"] == "copyable", row
        assert not row["parents"] and not (row.keys() - {"name", "copy_policy", "fields", "parents"}), row
        shapes[names[pin]] = [(field["name"], field["type"] if isinstance(field["type"], str)
                               else names[field["type"]["struct_impl_hash"]]) for field in row["fields"]]
    assert shapes.keys() == set(RECORDS), shapes
    return shapes


def legacy_shapes(executable, root):
    managed = Path(__file__).resolve().parents[3] / "examples/0010-balance-transfer/managed.py"
    fixture = runpy.run_path(str(managed))
    with server(executable, root / "legacy-author") as client:
        committed, _ = fixture["publish"](client.call)
    assert json.loads((Path(committed["package_path"]) / "manifest.json").read_text())["profile"] == "llmlang.spg.tables.v15"
    with server(executable, root / "legacy-import") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        snapshot = imported["snapshot_id"]
        assert snapshot == committed["snapshot_id"], imported
        workspace = client.call("open_workspace", {"snapshot_id": snapshot})
        bindings = workspace["structure_bindings"]
        assert len(bindings) == len(RECORDS), bindings
        declarations = {}
        for binding in bindings:
            pin = binding["struct_impl_hash"]
            row = imported_object(client, snapshot, "structures", pin)
            declaration = row["canonical_declaration"]
            assert row["struct_impl_hash"] == pin and declaration["name"] == binding["name"], binding
            declarations[pin] = declaration
    return committed, structure_shapes(declarations)


def migration_operations(version, shapes):
    yield {"op": "set_version", "version": version, "expected_version": None}
    for name in RECORDS:
        fields = [{"name": field, "type": kind if kind in C_SCALARS else {"struct_impl_hash": local(kind)}}
                  for field, kind in shapes[name]]
        layout_fields = [{"name": field, "options": [{"layout_hash": local(f"{kind}_layout")}]}
                         for field, kind in shapes[name] if kind not in C_SCALARS]
        yield {"op": "put_structure", "id": name, "name": f"{PACKAGE}.{name}", "parents": [],
               "copy_policy": "copyable", "fields": fields}
        yield {"op": "put_structure_layout", "id": f"{name}_layout", "structure": local(name),
               "target_abi_profile": TARGET, "fields": layout_fields}
        yield {"op": "put_structure_type", "id": f"{name}_type", "layout": local(f"{name}_layout")}
        yield {"op": "bind_structure_type", "name": f"{PACKAGE}.{name}", "target_abi_profile": TARGET,
               "chosen_type": local(f"{name}_type"), "expected_type": None}


def c_geometry(shapes, root):
    source = root / "legacy-record-layouts.c"
    probe = root / "legacy-record-layouts"
    lines = ["#include <stddef.h>", "#include <stdint.h>", "#include <stdio.h>",
             "#if !defined(__linux__) || !defined(__x86_64__) || !defined(__LP64__)",
             '#error "The layout oracle requires Linux x86-64 System V"', "#endif"]
    for name in RECORDS:
        lines += [f"struct {name} {{", *[f"    {C_SCALARS.get(kind, f'struct {kind}')} {field};"
                                       for field, kind in shapes[name]], "};"]
    lines += ["int main(void)", "{"]
    for name in RECORDS:
        lines.append(f'    printf("{name} %zu %zu %zu", sizeof(struct {name}), _Alignof(struct {name}), '
                     f'sizeof(struct {name}[2]) - sizeof(struct {name}));')
        for field, _ in shapes[name]:
            lines.append(f'    printf(" %zu %zu", offsetof(struct {name}, {field}), sizeof(((struct {name} *)0)->{field}));')
        lines.append('    putchar(\'\\n\');')
    lines += ["    return 0;", "}"]
    source.write_text("\n".join(lines) + "\n", encoding="utf-8")
    with run_timing.step("compiler", "independent System V C layout oracle"):
        subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", source, "-o", probe], check=True, timeout=30)
    with run_timing.step("process", "measure legacy declaration geometry"):
        output = subprocess.check_output([probe], text=True, timeout=10)
    geometries = {}
    for line in output.splitlines():
        name, *numbers = line.split()
        size, alignment, array_stride, *fields = map(int, numbers)
        assert len(fields) == 2 * len(shapes[name]), line
        offsets, sizes = fields[::2], fields[1::2]
        padding = []
        end = 0
        for offset, field_size in zip(offsets, sizes):
            if offset > end:
                padding.append({"offset": end, "size": offset - end})
            end = offset + field_size
        geometries[name] = {"size": size, "alignment": alignment, "array_stride": array_stride,
                            "field_offsets": offsets, "internal_padding": padding, "trailing_padding": size - end}
    assert geometries.keys() == shapes.keys(), output
    return geometries


def exact_shapes(executable, root, version, shapes, geometry):
    operations = list(migration_operations(version, shapes))
    with server(executable, root / "exact-author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EXACT_EDITION})
        forged = deepcopy(operations)
        ledger = next(op for op in forged if op.get("id") == "Ledger_layout")
        source = next(field for field in ledger["fields"] if field["name"] == "source")
        source["options"] = [{"layout_hash": local("Journal_layout")}]
        refused = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "wrong-source-layout", forged),
                              succeeds=False)
        assert "field source layout" in refused["message"] and "does not match declaration" in refused["message"], refused
        authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "exact-layouts", operations))
        verified = client.call("verify_workspace", scope(authored))
        assert verified["report"]["ok"], verified
        committed = client.call("commit_workspace", scope(authored))
    assert json.loads((Path(committed["package_path"]) / "manifest.json").read_text())["profile"] == "llmlang.spg.tables.v16"
    with server(executable, root / "exact-import") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        snapshot = imported["snapshot_id"]
        assert snapshot == committed["snapshot_id"], imported
        workspace = client.call("open_workspace", {"snapshot_id": snapshot})
        bindings = {binding["structure_name"]: binding for binding in workspace["structure_bindings"]}
        assert len(bindings) == len(RECORDS), bindings
        ids = authored["identities"]
        declarations = {}
        for name in RECORDS:
            binding = bindings[f"{PACKAGE}.{name}"]
            assert binding["target_abi_profile"] == TARGET and binding["type_hash"] == ids[f"{name}_type"], binding
            record_type = imported_object(client, snapshot, "structure_types", binding["type_hash"])
            assert record_type["layout_hash"] == ids[f"{name}_layout"], record_type
            layout = imported_object(client, snapshot, "structure_layouts", record_type["layout_hash"])
            assert layout["target_abi_profile"] == TARGET and layout["struct_impl_hash"] == ids[name], layout
            descriptor = dict(layout["layout_descriptor"])
            expected_fields = {field: {"layout_hash": ids[f"{kind}_layout"]} for field, kind in shapes[name]
                               if kind not in C_SCALARS}
            assert descriptor.pop("fields", {}) == expected_fields, layout
            assert descriptor == geometry[name], (name, descriptor, geometry[name])
            row = imported_object(client, snapshot, "structures", layout["struct_impl_hash"])
            declarations[layout["struct_impl_hash"]] = row["canonical_declaration"]
        assert structure_shapes(declarations) == shapes, declarations
    return committed


def check_managed_layout_migration(legacy, exact, root):
    with run_timing.step("scenario", "author, publish and import legacy transfer"):
        legacy_snapshot, shapes = legacy_shapes(legacy, root)
    geometry = c_geometry(shapes, root)
    with run_timing.step("scenario", "migrate, publish and import exact declarations"):
        migrated = exact_shapes(exact, root, legacy_snapshot["version"], shapes, geometry)
    return {"legacy_snapshot": legacy_snapshot["snapshot_id"], "v16_snapshot": migrated["snapshot_id"],
            "records": {name: {"fields": shapes[name], **geometry[name]} for name in RECORDS}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("legacy_server", type=Path)
    parser.add_argument("v16_server", type=Path)
    args = parser.parse_args()
    with run_timing.run("managed-layout-migration"), TemporaryDirectory() as directory:
        result = check_managed_layout_migration(args.legacy_server.resolve(), args.v16_server.resolve(), Path(directory))
    print(json.dumps(result, indent=2))
