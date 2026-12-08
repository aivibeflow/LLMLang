"""Hydrate and test archived binary64/extended square-root migrations."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import f80_copysign_archive as archive
from mcp_e2e import server, stop_suite_daemon


COHORTS = {
    "dbc3c978": 9,
    **{revision: config[0] for revision, config in archive.ARCHIVES.items()},
}
ALIASES = {"f64": ("libm.sqrt_f64", "libm.sqrt"), "f80": ("libm.sqrt_f80", "libm.sqrtl")}
RETAINED = "builtin.trap"


def isolated(revision, package, selected):
    if revision != "dbc3c978":
        return archive.isolated(revision, package, selected)
    archive.ARCHIVES[revision] = (9, set())
    identity, state = archive.isolated(revision, package, selected)
    if package == "builtin":
        _, original = archive.program(revision, package)
        signatures = original["tables"]["function_signatures"]
        sentinel = next(key for key, row in signatures.items() if "UI16" in row["function_signature_content"])
        state["tables"]["function_signatures"][sentinel] = signatures[sentinel]
        state["tables"] = archive.canonical(state["tables"])
        identity = hashlib.sha256(json.dumps(
            ["llmlang-server-snapshot/v1", state], ensure_ascii=False, separators=(",", ":")
        ).encode()).hexdigest()
    return identity, state


def selected_bindings(state):
    tables = state["tables"]
    return {
        (tables["interfaces"][row["interface_hash"]]["name"], row["arch"], row["os"]): row["impl_hash"]
        for row in tables["bindings"].values()
    }


def exercise(revision, executable, source):
    aliases = {kind: pair for kind, pair in ALIASES.items() if kind != "f80" or revision != "dbc3c978"}
    roots = {f"builtin.sqrt_{kind}" for kind in aliases}
    old_id, builtin = isolated(revision, "builtin", roots | {RETAINED})
    alias_names = {alias for pair in aliases.values() for alias in pair}
    libm_id, libm = isolated(revision, "libm", alias_names)
    before = selected_bindings(libm)
    for kind, (arity_name, c_name) in aliases.items():
        assert before[(arity_name, "", "")] == before[(c_name, "", "")], (revision, kind)
    if executable is None:
        print(f"v{COHORTS[revision]} {revision}: hydrated authenticated input and shared aliases")
        return
    with TemporaryDirectory(prefix="llmlang-ieee-sqrt-archive-") as directory:
        path = Path(directory) / "state"
        path.mkdir(mode=0o700)
        state_file = path / "state.json"
        (path / "packages").mkdir()
        state_file.write_text(json.dumps({
            "sequence": 0, "snapshots": {old_id: builtin, libm_id: libm}, "workspaces": {},
        }))
        result = json.loads(subprocess.check_output([
            executable, f"--migrate-v{COHORTS[revision]}-copy", "--state-dir", path,
        ], timeout=120))
        snapshots = json.loads(state_file.read_text())["snapshots"]
        ids = result["snapshot_ids"]
        assert result["smoke_snapshot_id"] == ids[old_id], (revision, result)
        retained = {scope[0] for scope in archive.exports(snapshots[ids[old_id]])}
        assert retained == {RETAINED} | (roots - {f"builtin.sqrt_{kind}" for kind in source}), retained
        migrated = snapshots[ids[libm_id]]
        bodies = archive.exports(migrated)
        bindings = selected_bindings(migrated)
        assert before.keys() == bindings.keys() == bodies.keys(), (revision, bindings)
        for kind, (arity_name, c_name) in aliases.items():
            first, second = (arity_name, "", ""), (c_name, "", "")
            assert bindings[first] == bindings[second], (revision, kind)
            if kind in source:
                assert bodies[first] == source[kind] and bindings[first] != before[first], (revision, kind)
            else:
                assert bodies[first] == archive.exports(libm)[first], (revision, kind)
        try:
            with server(executable, path, state_store="json") as client:
                built = client.call("build_package", {"snapshot_id": ids[libm_id], "target": "linux-x86_64"})
        finally:
            stop_suite_daemon(path)
        assert Path(built["artifact"]).is_file(), built
        assert set(built["exports"]) == alias_names, built
        for arity_name, c_name in aliases.values():
            assert built["exports"][arity_name] == built["exports"][c_name], built
        print(f"v{COHORTS[revision]} {revision}: migrated exact wrappers and compiled shared aliases")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path)
    parser.add_argument("--f80", type=Path)
    parser.add_argument("--f64", type=Path)
    args = parser.parse_args()
    source = {kind: path.read_text().strip() for kind in ALIASES
              if (path := getattr(args, kind)) is not None}
    if args.server and not source:
        parser.error("--server requires --f64 and/or --f80 so the expected migrated width is explicit")
    for revision in COHORTS:
        exercise(revision, args.server.resolve() if args.server else None, source)
