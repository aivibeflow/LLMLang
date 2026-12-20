"""Replay the selected renderer append through ordinary HTTP MCP publication."""

import argparse
from contextlib import redirect_stdout
from hashlib import sha256
import json
import os
from pathlib import Path
import resource
import sys
from tempfile import TemporaryDirectory

from renderer_append_reservation_e2e import (
    APPEND, APPEND_CONTRACT, BUILTIN, RUSTC_HASH, RUSTC_VERSION, STDLIB, SYSCALLS, observe_library,
)
from stdlib_vector_reference import body_hashes
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import session
from unified_first_block_e2e import author_stdlib, check_stdio_build, import_linux_stdio, open_workspace, package_tables
from unified_framing_vector_e2e import author_providers
from unified_size_spelling_e2e import apply, digest
from unified_stdlib_byte_sequence_e2e import BUILD, clean_git_package, fixture, operations
from unified_stdlib_vector_e2e import CONTRACT, EXPECTED_AST, ORIGINAL

NAME = "extend_from_slice"
EXPORT = f"stdlib.{NAME}"
IMPORTS = {"builtin:native_package": BUILTIN, "syscalls:native_package": SYSCALLS}


def check_authoring(client, workspace):
    archived, signature, source = fixture(NAME, ORIGINAL)
    assert archived["providedContractHash"] == APPEND_CONTRACT
    address = {"workspace_id": workspace["workspace_id"]}
    before = client.call("inspect_workspace", address)
    raw = {**address, "mode": "raw"}
    tables = client.call("inspect_spg", raw)["tables"]
    for label, body, rule in (
        ("zero-reserve", source.replace("slice::len(source)", "0"), CONTRACT),
        ("unchecked-fallible-reserve", source.replace("vector::reserve", "vector::try_reserve"), CONTRACT),
        ("changed-contract", source, "true"),
    ):
        assert (body, rule) != (source, CONTRACT)
        error = apply(client, workspace, label, operations(NAME, signature, body, rule), succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
        assert client.call("inspect_workspace", address) == before
        assert client.call("inspect_spg", raw)["tables"] == tables

    renamed = source.replace("element", "item")
    assert renamed != source
    conflict = apply(client, workspace, "append-renamed-binding",
                     operations(NAME, signature, renamed, CONTRACT)[:2], succeeds=False)
    assert conflict["code"] == "InvalidArguments" and "conflicting immutable implementation" in conflict["message"]
    assert client.call("inspect_workspace", address) == before
    assert client.call("inspect_spg", raw)["tables"] == tables

    spaced = " \n" + source.replace("{", "{\n    ", 1) + "\n "
    staged = apply(client, workspace, "replay-exact-append", operations(NAME, signature, spaced, CONTRACT)[:2])
    assert staged["identities"][NAME] == APPEND
    checks = [row for row in verify(client, staged)["report"]["report"]["sequence_checks"]
              if row["implementation_hash"] == APPEND]
    assert len(checks) == 2 and {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}
    assert all(row["status"] == "VERIFIED" and row["contract_hash"] == APPEND_CONTRACT
               and not row.get("primitive_assumptions") for row in checks), checks
    committed = publish(client, staged)
    assert committed["version_hash"] == STDLIB and committed["imports"] == IMPORTS
    row = package_tables(client, "stdlib")["functions"][APPEND]
    assert row["canonicalBody"] == source and row["canonicalTextVersion"] == 1
    assert row["semanticBody"] == EXPECTED_AST
    assert row["bodyHash"] == body_hashes()[NAME]
    assert row["functionSignatureHash"] == archived["functionSignatureHash"]
    assert row["providedContractHash"] == APPEND_CONTRACT
    assert not row["arch"] and not row["os"]
    assert APPEND == digest("llmlang-implementation/v2", {
        "function_signature_hash": archived["functionSignatureHash"],
        "body_hash": row["bodyHash"],
        "provided_contract_hash": APPEND_CONTRACT,
    })
    return row, checks


def build(client, level, signature_hash, receipt=None):
    request = {**BUILD, "optimize": bool(level), "expected_version_hash": STDLIB, "expected_imports": IMPORTS}
    if receipt is not None:
        request["expected_build_inputs"] = receipt
    result = client.call("build_package", request)
    assert result["exports"][EXPORT] == f"llmlang_source_{APPEND}"
    inputs = result["build_inputs"]
    interface = digest("llmlang-server-interface-v2", {
        "name": EXPORT, "public_contract_hash": APPEND_CONTRACT, "function_signature_hash": signature_hash,
    })
    assert {"package_name": "stdlib", "interface_hash": interface, "impl_hash": APPEND} in inputs["bindings"]
    assert inputs["rustc"] == RUSTC_VERSION and inputs["target"] == BUILD["target"]
    assert inputs["optimize"] == bool(level) and inputs["imports"] == IMPORTS
    if receipt is not None:
        assert result["build_inputs"] == receipt
    return result


def exercise(server, linux_io, rustc, work):
    assert sha256(rustc.read_bytes()).hexdigest() == RUSTC_HASH
    os.environ["RUSTC"] = str(rustc)
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    with session(server, work / "author", shutdown_timeout=60) as client:
        base, io_receipt = import_linux_stdio(client, linux_io)
        _, _, _, pins = author_providers(client, builtin=base["builtin"],
                                         stdlib_workspace=open_workspace(client, "stdlib"))
        assert pins[NAME] == APPEND
        with redirect_stdout(sys.stderr):
            publication = author_stdlib(client)
        assert publication["version_hash"] == STDLIB and publication["imports"] == IMPORTS
        dump = Path(publication["package_path"]) / "functions.dump"
        original_bytes = dump.read_bytes()
        record, checks = check_authoring(client, open_workspace(client, "stdlib"))
        assert dump.read_bytes() == original_bytes
        signature_hash = record["functionSignatureHash"]
        receipts = {level: build(client, level, signature_hash)["build_inputs"] for level in (0, 3)}
        packages = (base["builtin"], base["syscalls"], publication)
        archives = [clean_git_package(work / package["package_name"], package) for package in packages]

    matrix = {}
    for backend in ("file", "sqlite"):
        with session(server, work / f"cold-{backend}", backend, shutdown_timeout=60) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            missing = client.call("import_package", {"path": str(archives[-1])}, succeeds=False)
            assert missing["code"] == "MissingDependency", missing
            for path, package in zip(archives, packages, strict=True):
                restored = client.call("import_package", {"path": str(path)})
                assert all(restored[key] == package[key] for key in ("version_hash", "imports")), restored
            assert package_tables(client, "stdlib")["functions"][APPEND] == record
            cold_record, cold_checks = check_authoring(client, open_workspace(client, "stdlib"))
            assert cold_record == record
            assert [(row["kind"], row["rule_hash"]) for row in cold_checks] == [
                (row["kind"], row["rule_hash"]) for row in checks
            ]
            for level, receipt in receipts.items():
                built = build(client, level, signature_hash, receipt)
                check_stdio_build(built, io_receipt, level)
                library = Path(built["artifact"])
                probe = work / f"{backend}-o{level}"
                probe.mkdir()
                cases = observe_library(rustc, library, probe, level)["cases"]
                matrix[f"{backend}-O{level}"] = {
                    "artifact_sha256": sha256(library.read_bytes()).hexdigest(),
                    "cases": {mode: {key: case[key] for key in ("returncode", "stdout", "stderr")}
                              for mode, case in cases.items()},
                }

    return {
        "stdlib": STDLIB, "imports": IMPORTS, "append_impl_hash": APPEND,
        "provided_contract_hash": APPEND_CONTRACT, "body_hash": record["bodyHash"],
        "canonical_text_sha256": sha256(record["canonicalBody"].encode()).hexdigest(),
        "functions_dump_sha256": sha256(original_bytes).hexdigest(),
        "server_sha256": sha256(server.read_bytes()).hexdigest(),
        "rustc_sha256": RUSTC_HASH,
        "sequence_checks": [{key: row[key] for key in ("kind", "status", "rule_hash")} for row in checks],
        "build_inputs": receipts, "matrix": matrix,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "linux_io", "rustc"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    with TemporaryDirectory(prefix="append-publication-") as work:
        report = exercise(args.server.resolve(strict=True), args.linux_io.resolve(strict=True),
                          args.rustc.resolve(strict=True), Path(work))
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
