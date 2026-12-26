"""Compare AST and named presentations of the same reviewed syscall publication."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import scope
from unified_duplicates_e2e import session
from unified_first_block_e2e import open_workspace, package_tables


def archive(directory, receipt, package):
    publication = receipt["publications"][package]
    path = directory / "packages" / package
    for name, digest in publication["archive_files"].items():
        assert sha256((path / name).read_bytes()).hexdigest() == digest, (package, name)
    return path


def active_transfers(client, implementations):
    functions = package_tables(client, "syscalls")["functions"]
    return [functions[implementation] for implementation in implementations]


def check_store(server, state, store, builtin, old, new, expected, implementations):
    with session(server, state, store, shutdown_timeout=60) as client:
        assert not client.call("inspect_spg", {})["packages"]
        client.call("import_package", {"path": str(builtin)})
        client.call("import_package", {"path": str(old)})
        original = active_transfers(client, implementations)
        assert all("canonicalTextVersion" not in row for row in original)
        draft = open_workspace(client, "syscalls")

        candidate = {"path": str(new)}
        refused = client.call("import_package", candidate, succeeds=False)
        assert refused["code"] == "Conflict", refused
        assert active_transfers(client, implementations) == original

        client.call("import_package", {**candidate, "expected_current": expected})
        named = active_transfers(client, implementations)
        for archived_row, named_row in zip(original, named, strict=True):
            assert named_row["canonicalTextVersion"] == 1
            assert archived_row["canonicalBody"] == named_row["semanticBody"]
            for key in ("bodyHash", "implHash", "functionSignatureHash", "providedContractHash", "arch", "os"):
                assert archived_row[key] == named_row[key], key

        stale = client.call("commit_workspace", scope(draft), succeeds=False)
        assert stale["code"] == "Conflict" and "superseded" in stale["message"], stale
        client.call("import_package", {"path": str(old), "expected_current": expected})
        assert active_transfers(client, implementations) == original
        assert client.call("commit_workspace", scope(draft), succeeds=False) == stale

    print(f"{store}: both presentations restored with explicit replacement and the prior draft stayed stale")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="unified-conformance daemon")
    parser.add_argument("ast_output", type=Path, help="retained Linux I/O archive with AST-only read and write")
    parser.add_argument("named_output", type=Path, help="retained Linux I/O archive with named read and write")
    args = parser.parse_args()
    archived, named = (json.loads((output / "replay.json").read_bytes())
                       for output in (args.ast_output, args.named_output))
    assert archived["target"] == named["target"] == {"arch": "x86_64", "os": "linux"}
    old, new = (receipt["publications"]["syscalls"] for receipt in (archived, named))
    expected = {field: old[field] for field in ("version_hash", "imports")}
    assert all(new[field] == value for field, value in expected.items())
    assert old["archive_files"]["functions.dump"] != new["archive_files"]["functions.dump"]
    implementations = []
    for name in ("read", "write"):
        implementation = named["syscall_implementations"][name]["implementation_hash"]
        assert all(receipt["syscall_implementations"][name]["implementation_hash"] == implementation
                   for receipt in (archived, named))
        implementations.append(implementation)

    with TemporaryDirectory(prefix="llmlang-transfer-presentation-") as directory:
        builtin = archive(args.named_output, named, "builtin")
        old_path = archive(args.ast_output, archived, "syscalls")
        new_path = archive(args.named_output, named, "syscalls")
        for store in ("file", "sqlite"):
            check_store(args.server, Path(directory) / store, store, builtin, old_path, new_path,
                        expected, implementations)


if __name__ == "__main__":
    main()
