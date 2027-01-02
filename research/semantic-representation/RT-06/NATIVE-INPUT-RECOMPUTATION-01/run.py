"""Compare same-manifest changed native input against cold Toolchain recomputation."""

import argparse
import ctypes
from hashlib import sha256
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import EDITION, PLAIN, VERSION, binding, declaration, make_archive
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons


def sha(path):
    """Bind a source, native link input or executable by its exact fixture bytes."""
    return sha256(path.read_bytes()).hexdigest()


def author(client, archive):
    """Publish one exact target provider contract and one ordinary C ABI caller."""
    workspace = client.call("create_package", {"name": "native_recompute", "language_version": EDITION})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "author", [
        VERSION, PLAIN, declaration("adjustment", "adjustment", archive), *binding("adjustment", target=True),
        {"op": "put_function", "id": "run", "signature": "(value: I32) -> I32",
         "canonical_body": "{ native_recompute::adjustment(value) }", "provided_contract": local("plain")},
        *binding("run", exported=True),
    ]))
    return client.call("commit_workspace", scope(edited)), edited["identities"]


def inspect(client, workspace, ids):
    """Extract native dependency and verification fields that should survive catalog changes."""
    root = f"llmlang://workspace/{workspace['workspace_id']}/object"
    run = read_object(client, f"{root}/functions/{ids['run']}")
    adjustment = read_object(client, f"{root}/functions/{ids['adjustment']}")
    assert "native_recompute::adjustment(value)" in run["row"]["canonical_body"]
    caller = [(item["relation"], item["uri"].split("/object/")[1]) for item in run["outgoing"]
              if item["relation"] in ("Callee", "RequiredContract")]
    assert ("Callee", f"functions/{ids['adjustment']}") in caller
    source = [(item["relation"], item["uri"].split("/object/")[1]) for item in adjustment["outgoing"]
              if item["relation"] == "Import"]
    relation, = source
    imports = read_object(client, f"{root}/{relation[1]}")["row"]
    report = client.call("verify_workspace", scope(workspace))["report"]["report"]
    foreign, = [item for item in report["primitive_boundaries"] if item["primitive"] == "c_import"]
    assert report["status"] == "ASSUMPTIONS_RECORDED" and foreign["status"] == "ASSUMED"
    return {"caller": sorted(caller), "provider": source, "import": imports,
            "foreign_assumption": foreign["primitive_contract_hash"], "verdict": report["status"]}


def native(client, publication, archive, expected, level, scratch):
    """Run the ordinary linker, observe every admitted input, and keep exact archive provenance."""
    client.install_archives(archive)
    output = client.call("build_package", {"snapshot_id": publication["snapshot_id"],
                                          "target": "linux-x86_64", "artifact_kind": "c_shared",
                                          "optimize": level != 0})
    # Independent path names prevent the dynamic loader from retaining the earlier handle.
    library = scratch / f"{archive.parent.name}-{level}.so"
    library.write_bytes(Path(output["artifact"]).read_bytes())
    dyn = ctypes.CDLL(str(library))
    fn = dyn.llmlang_c_run
    fn.argtypes = [ctypes.c_int32]
    fn.restype = ctypes.c_int32
    rows = [[value, fn(value)] for value in range(-16, 17)]
    assert rows == [[value, value + expected] for value in range(-16, 17)]
    observed, = output["native_imports"].values()
    assert observed["symbol"] == "adjustment" and observed["library"] == "recompute_inputs"
    return {"values": rows, "archive_sha256": sha(archive), "imports": observed, "artifact_sha256": sha(library)}


def trials(binary, root):
    """Recompute all shared-object results in independently empty and already used catalogs."""
    source = (HERE / "provider.c").read_text()
    archives = {}
    for name, value in (("before", 31), ("after", 47)):
        directory = root / name
        directory.mkdir()
        archives[name] = make_archive(directory, "recompute_inputs", source, "-O2", f"-DINCREMENT={value}")
    assert sha(archives["before"]) != sha(archives["after"])
    observations = {}
    with server(binary, root / "primed", state_store="sqlite") as client:
        publication, identities = author(client, archives["before"])
        workspace = client.call("open_workspace", {"snapshot_id": publication["snapshot_id"]})
        original_scope = inspect(client, workspace, identities)
        for name, value in (("before", 31), ("after", 47)):
            output_dir = root / f"primed-{name}"
            output_dir.mkdir()
            observations[name] = {
                "primed": {level: native(client, publication, archives[name], value, level, output_dir) for level in (0, 3)}
            }
            assert inspect(client, workspace, identities) == original_scope
    for name, value in (("before", 31), ("after", 47)):
        output_dir = root / f"cold-{name}"
        output_dir.mkdir()
        with server(binary, output_dir / "empty-catalog", state_store="sqlite") as fresh:
            imported = fresh.call("import_package", {"path": publication["package_path"]})
            assert imported["snapshot_id"] == publication["snapshot_id"]
            workspace = fresh.call("open_workspace", {"snapshot_id": publication["snapshot_id"]})
            assert inspect(fresh, workspace, identities) == original_scope
            observations[name]["cold"] = {level: native(fresh, publication, archives[name], value, level, output_dir)
                                          for level in (0, 3)}
        for level in (0, 3):
            for field in ("values", "archive_sha256", "imports"):
                assert observations[name]["primed"][level][field] == observations[name]["cold"][level][field], (name, level, field)
    assert all(a[1] != b[1] for a, b in zip(observations["before"]["primed"][0]["values"],
                                           observations["after"]["primed"][0]["values"], strict=True))
    return {"input_scope": original_scope, "identities": identities, "observations": observations}


def main():
    """Publish the exact conditional verification and native observation ledger."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-native-scope-") as scratch:
        try:
            result = trials(args.server, Path(scratch))
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "python": platform.python_version(), "kernel": platform.release(), "server_sha256": sha(args.server),
        "native_tools": {name: subprocess.check_output([name, "--version"], text=True).splitlines()[0]
                         for name in ("cc", "ar")},
        "sources": {path.name: sha(path) for path in (Path(__file__), HERE / "provider.c",
                    ROOT / "draft/build/server/tests/c_import_target.py")}, **result,
    }, indent=2))


if __name__ == "__main__":
    main()
