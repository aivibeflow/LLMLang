"""Compile migrated F80 bindings from exact archived v9-v11 Git snapshots.

Run with the current server executable and a checkout containing the archive commits.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

from mcp_e2e import server as run_server

REPOSITORY = Path(__file__).resolve().parents[4]
SOURCE = Path(__file__).resolve().parents[3] / "src/server/upgrade/f80_copysign.llm"
COLUMNS = {
    "bindings": ("version_hash", "interface_hash", "arch", "os"),
    "contract_rules": ("contract_hash", "rule_hash"),
    "contracts": ("contract_hash",),
    "function_signatures": ("function_signature_hash",),
    "functions": ("impl_hash",),
    "interfaces": ("interface_hash",),
    "structure_bindings": ("version_hash", "name"),
    "structure_layouts": ("layout_hash",),
    "structure_types": ("type_hash",),
    "structures": ("struct_impl_hash",),
    "verification_obligations": ("obligation_hash",),
    "verification_runs": ("run_id",),
    "versions": ("version_hash",),
}


def stored(revision, package, name):
    return json.loads(subprocess.check_output([
        "git", "-C", REPOSITORY, "show", f"{revision}:draft/packages/{package}/{name}.json",
    ]))


def canonical(value):
    if isinstance(value, dict):
        return {key: canonical(value[key]) for key in sorted(value)}
    if isinstance(value, list):
        return [canonical(item) for item in value]
    return value


def logical(value):
    if not isinstance(value, dict) or len(value) != 1:
        return value
    key, content = next(iter(value.items()))
    if key in {"stringValue", "boolValue"}:
        return content
    if key == "intValue":
        return int(content)
    if key == "nullValue":
        return None
    if key == "listValue":
        return [logical(item) for item in content.get("values", [])]
    if key == "objectValue":
        return {field.get("key", ""): logical(field["value"]) for field in content.get("fields", [])}
    return value


def program(revision, name):
    metadata = stored(revision, name, "package")
    manifest = stored(revision, name, "manifest")
    manifest.pop("profile")
    tables = {}
    for table, columns in sorted(COLUMNS.items()):
        entries = {}
        for original in stored(revision, name, table):
            row = {re.sub(r"([A-Z])", r"_\1", key).lower(): logical(value)
                   for key, value in original.items()}
            if table == "contracts":
                row.setdefault("user_request_texts", [])
                row.setdefault("review_records", [])
            if table == "structure_bindings" and {"arch", "os"} <= row.keys():
                columns = ("version_hash", "name", "arch", "os")
            key = ":".join(row[column] for column in columns)
            assert key not in entries, (name, table, key)
            entries[key] = row
        tables[table] = canonical(entries)
    state = {"name": name, "selection": metadata["selection"], "manifest": manifest, "tables": tables}
    fingerprint = hashlib.sha256(json.dumps(
        ["llmlang-server-snapshot/v1", state], ensure_ascii=False, separators=(",", ":")
    ).encode()).hexdigest()
    assert fingerprint == metadata["snapshot_id"], (name, fingerprint, metadata["snapshot_id"])
    return fingerprint, state



ARCHIVES = {
    "08036374": (9, {"libm.copysignl"}),
    "f568aaaf": (9, {"libm.copysign_f80"}),
    "4eecc297": (10, {"libm.copysign_f80"}),
    "5b34d881": (10, {"libm.copysignl"}),
    "0226a91a": (11, {"libm.copysignl", "libm.fabsl"}),
}

def isolated(revision, name, selected):
    _, snapshot = program(revision, name)
    tables = snapshot["tables"]
    tables["interfaces"] = {key: row for key, row in tables["interfaces"].items()
                            if row["name"] in selected}
    assert len(tables["interfaces"]) == len(selected)
    tables["bindings"] = {key: row for key, row in tables["bindings"].items()
                          if row["interface_hash"] in tables["interfaces"]}
    assert len(tables["bindings"]) >= len(selected)
    impls = {row["impl_hash"] for row in tables["bindings"].values()}
    tables["functions"] = {key: row for key, row in tables["functions"].items() if key in impls}
    sigs = {row["function_signature_hash"] for row in tables["functions"].values()}
    if revision == "08036374" and name == "builtin":
        # The unabridged builtin graph contains the unsigned spelling that
        # activates the v9 edition migration for this exact historical cohort.
        sigs.add(next(key for key, row in tables["function_signatures"].items()
                      if "UI16" in row["function_signature_content"]))
    tables["function_signatures"] = {key: row for key, row in tables["function_signatures"].items()
                                     if key in sigs}
    contracts = {row["provided_contract_hash"] for row in tables["functions"].values()}
    contracts |= {row["public_contract_hash"] for row in tables["interfaces"].values()}
    tables["contracts"] = {key: row for key, row in tables["contracts"].items() if key in contracts}
    tables["contract_rules"] = {key: row for key, row in tables["contract_rules"].items()
                                if row["contract_hash"] in contracts}
    for table in set(tables) - {"interfaces", "bindings", "functions", "function_signatures",
                                "contract_rules", "contracts", "versions"}:
        tables[table] = {}
    if ARCHIVES[revision][0] == 11:
        for version in tables["versions"].values():
            bindings = [row for row in tables["bindings"].values()
                        if row["version_hash"] == version["version_hash"]]
            material = json.dumps(
                {"content": {"bindings": bindings}, "key": "llmlang-server-bindings-v3"},
                ensure_ascii=False, separators=(",", ":"), sort_keys=True,
            ).encode()
            version["binding_hash"] = hashlib.sha256(b"llmlang-spg-content/v1\0" + material).hexdigest()
    identity = hashlib.sha256(json.dumps(
        ["llmlang-server-snapshot/v1", snapshot], ensure_ascii=False, separators=(",", ":")
    ).encode()).hexdigest()
    return identity, snapshot


def exports(snapshot):
    tables = snapshot["tables"]
    return {
        (tables["interfaces"][row["interface_hash"]]["name"], row["arch"], row["os"]):
        tables["functions"][row["impl_hash"]]["canonical_body"]
        for row in tables["bindings"].values()
    }


F80_RETIRED = {"builtin.copysign_f80"} | {
    f"builtin.{direction}_{suffix}_f80" for direction in ("from", "to")
    for suffix in ("e4m3fn", "e5m2", "f16", "f32", "f64")
}
F80_RETAINED = "builtin.trap"


def archived_integer_conversions(revision):
    unsigned = "ui" if revision == "08036374" else "u"
    return {f"builtin.{direction}_{family}{width}_f80"
            for direction in ("from", "to", "try_to")
            for family in ("i", unsigned) for width in (8, 16, 32, 64)}


def exercise(server, revision, directory, source):
    version, selected = ARCHIVES[revision]
    retired = F80_RETIRED | archived_integer_conversions(revision)
    old_builtin_id, builtin = isolated(revision, "builtin", retired | {F80_RETAINED})
    assert {name for name, _, _ in exports(builtin)} == retired | {F80_RETAINED}, revision
    old_libm_id, libm = isolated(revision, "libm", selected)
    state = directory / "state.json"
    (directory / "packages").mkdir()
    state.write_text(json.dumps({
        "sequence": 0, "snapshots": {old_builtin_id: builtin, old_libm_id: libm}, "workspaces": {},
    }))
    result = json.loads(subprocess.check_output([
        server, f"--migrate-v{version}-copy", "--state-dir", directory,
    ], timeout=120))
    snapshots = json.loads(state.read_text())["snapshots"]
    ids = result["snapshot_ids"]
    assert result["smoke_snapshot_id"] == ids[old_builtin_id], (revision, result)
    retained = {scope: body for scope, body in exports(builtin).items() if scope[0] == F80_RETAINED}
    migrated_builtin = snapshots[ids[old_builtin_id]]
    assert exports(migrated_builtin) == retained, revision
    assert {row["name"] for row in migrated_builtin["tables"]["interfaces"].values()} == {F80_RETAINED}
    assert [row["canonical_body"] for row in migrated_builtin["tables"]["functions"].values()] == list(retained.values())
    bodies = exports(snapshots[ids[old_libm_id]])
    assert bodies.keys() == exports(libm).keys(), (revision, bodies)
    for (name, _, _), body in bodies.items():
        expected = f"{{ let magnitude = value; let sign = 0.0f80; {source} }}" if name == "libm.fabsl" else source
        assert body == expected, (revision, name, body)
    with run_server(server, directory, state_store="json") as client:
        built = client.call("build_package", {"snapshot_id": ids[old_libm_id], "target": "linux-x86_64"})
        assert Path(built["artifact"]).is_file(), built
    print(f"v{version} {revision}: migrated exact F80 bindings and compiled linux-x86_64")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    source = SOURCE.read_text().strip()
    for revision in ARCHIVES:
        with tempfile.TemporaryDirectory(prefix="llmlang-f80-archive-") as directory:
            exercise(args.server.resolve(), revision, Path(directory), source)


if __name__ == "__main__":
    main()
