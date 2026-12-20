"""Cold-replay ordinary bootstrap stdin and refuse the remaining stdio forwarding candidates."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_current_frame_preflight_e2e import (
    EMPTY, TARGET, import_receipt, retain_interfaces, retain_types,
)
from active_linux_open_acquisition_e2e import compile_rust
from bootstrap_spg_framing_e2e import (
    MAGIC, canonical_row_digest, frames, logical_dump_row, projected_index, protobuf_field,
    verification_obligation_record,
)
from mcp_e2e import DRAFT, local, scope
from unified_cycle_e2e import publish, verify
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply


OWNER = "bootstrap_scalar_stdio"
NAMES = ("stdin", "stdout", "read", "write_all")
EXPORT = f"{OWNER}.stdin"


def archive_sources():
    archive = DRAFT / "packages" / OWNER
    rows = json.loads((archive / "functions.json").read_text())
    return {
        name: next(row["canonicalBody"] for row in rows
                   if f"stdlib::io::{name}(" in row["canonicalBody"])
        for name in NAMES
    }


def check_backend(client, root, receipt, sources):
    publication = receipt["publications"]["stdlib"]
    tables = import_receipt(client, root, receipt)
    workspace = apply(client, create(client, OWNER), "pinned-stdlib", [{
        "op": "put_import", "library": "stdlib", "type": "native_package",
        "version": publication["version_hash"],
    }])
    workspace, records = retain_types(client, workspace, tables)
    workspace, interfaces, write = retain_interfaces(client, workspace, tables)
    workspace = apply(client, workspace, "retained-write", [write])
    assert workspace["identities"] == {"write_all": interfaces["stdlib.io.write_all"]["interfaceHash"]}

    address = {"workspace_id": workspace["workspace_id"]}
    inspection = {**address, "mode": "raw"}
    before = client.call("inspect_workspace", address)
    raw = client.call("inspect_spg", inspection)["tables"]
    assert not before["exports"]
    assert not any(raw[table] for table in ("functions", "bindings", "structure_bindings"))
    assert raw["structures"] == {pin: tables["structures"][pin] for pin in records.values()}

    def refuse(label, operation):
        error = apply(client, workspace, label, [operation], succeeds=False)
        assert error["code"] in ("ValidationFailed", "InvalidArguments"), error
        assert client.call("inspect_workspace", address) == before
        assert client.call("inspect_spg", inspection)["tables"] == raw
        return error

    queries = {}
    for name, source in sources.items():
        if name == "stdin":
            continue
        interface = interfaces[f"stdlib.io.{name}"]
        signature_hash = interface["functionSignatureHash"]
        signature = tables["function_signatures"][signature_hash]["functionSignatureContent"]
        required = interface["publicContractHash"]
        assert (required != EMPTY) == (name == "read")
        selected, = (
            binding for binding in publication["build_inputs"]["O0"]["bindings"]
            if binding["interface_hash"] == interface["interfaceHash"]
        )
        implementation = selected["impl_hash"]
        operation = {"op": "put_function", "id": name, "signature": signature,
                     "canonical_body": source, "provided_contract": EMPTY, **TARGET}
        error = refuse(f"exact-{name}-forward", operation)
        assert "requires linked caller assembly and ownership evidence" in error["message"], error
        report = error["verification"]["bootstrap_stdio_forward"]
        assert report["status"] == "REQUIRES_LINKED_NATIVE_CALLER", report
        evidence = report["provider"]
        assert evidence["status"] == "CHECKED_PROVIDER_AND_RUST_COMPARISON", evidence
        assert evidence["stdlib"]["version_hash"] == publication["version_hash"], evidence
        assert evidence["call_site"] == "/canonical_body/body/call", evidence
        assert evidence["call"]["callee_impl_hash"] == implementation, evidence
        assert evidence["call"]["required_contract_hash"] == required, evidence
        assert f"llmlang_source_{implementation}" in evidence["comparison_rust"], evidence
        obligation = evidence["obligation_candidate"]
        assert obligation["kind"] == "call_compatibility", obligation
        assert obligation["caller_impl_hash"] == report["candidate"]["impl_hash"], obligation
        assert obligation["callee_impl_hash"] == implementation, obligation
        assert obligation["caller_required_contract_hash"] == required, obligation
        queries[name] = evidence["query_hash"]

        wrong_target = refuse(f"wrong-{name}-target", {**operation, "arch": "aarch64"})
        assert "requires its exact Linux scope" in wrong_target["message"], wrong_target
        if name == "read":
            changed = re.sub(r"\bdst\b", "file", source)
            assert changed != source
            wrong_operand = refuse("wrong-read-operand", {**operation, "canonical_body": changed})
            assert not wrong_operand.get("verification", {}).get("bootstrap_stdio_forward")
    assert len(set(queries.values())) == len(NAMES) - 1, queries

    interface = interfaces["stdlib.io.stdin"]
    signature = tables["function_signatures"][interface["functionSignatureHash"]]["functionSignatureContent"]
    stdin = {"op": "put_function", "id": "stdin", "signature": signature,
             "canonical_body": sources["stdin"], "provided_contract": EMPTY, **TARGET}
    refuse("stdin-wrong-target", {**stdin, "arch": "aarch64"})
    refuse("stdin-rewrap-result", {**stdin, "canonical_body": "{ Ok(stdlib::io::stdin()?) }"})
    staged = apply(client, workspace, "ordinary-bootstrap-stdin", [stdin])
    implementation = staged["identities"]["stdin"]
    unbound = client.call("commit_workspace", scope(staged), succeeds=False)
    assert "package must select an export or entry point" in unbound["message"], unbound
    entry = apply(client, staged, "stdin-entry-point", [{
        "op": "set_entry_point", "implementation": implementation, "expected_implementation": None,
    }], succeeds=False)
    assert "bootstrap stdin requires an ordinary library binding" in entry["message"], entry
    selected = apply(client, staged, "bind-ordinary-bootstrap-stdin", [{
        "op": "put_interface", "id": "api", "name": EXPORT, "signature": signature, "public_contract": EMPTY,
    }, {"op": "bind", "interface": local("api"), "implementation": implementation, "expected_implementation": None, **TARGET}])
    tail_row = client.call("inspect_spg", inspection)["tables"]["functions"][implementation]
    selected = apply(client, selected, "same-stdin-explicit-return", [
        {**stdin, "canonical_body": "{ return stdlib::io::stdin(); }"},
    ])
    assert selected["identities"]["stdin"] == implementation, selected
    functions = client.call("inspect_spg", inspection)["tables"]["functions"]
    assert set(functions) == {implementation}, functions
    returned = functions[implementation]
    for name in ("implHash", "bodyHash", "canonicalTextVersion", "canonicalBody", "semanticBody"):
        assert returned[name] == tail_row[name], (name, returned, tail_row)
    assert returned == tail_row, (returned, tail_row)
    verified = verify(client, selected)
    verified_report = verified["report"]["report"]
    assert verified_report["bootstrap_stdin_native_source"] == "CHECKED_CONDITIONAL", verified_report
    proven = verified_report["bootstrap_stdin"][implementation]
    ownership = proven["ownership"]
    assert ownership["scope"] == "normal_returns" and ownership["record_impl_hash"] == records["File"], ownership
    assert [(entry["channel"], entry["ownership"]["returned_owner"]) for entry in ownership["returns"]] == [
        ("outer_error", False), ("typed_io_error", False), ("owned_file", True),
    ], ownership
    assert all(entry["ownership"]["wrapper_cleanup_attempts"] == 0 for entry in ownership["returns"]), ownership
    assert proven["native"]["status"] == "CHECKED_ASSEMBLED_TAIL", proven
    provider, = (entry["impl_hash"] for entry in publication["build_inputs"]["O0"]["bindings"]
                 if entry["interface_hash"] == interface["interfaceHash"])
    assert ownership["provider"] == provider and proven["native"]["caller_edge"]["callee_impl_hash"] == provider, proven
    assert proven["native"]["caller_edge"]["required_contract_hash"] == EMPTY, proven
    checks = verified["dependency_upgrade"]["checks"]
    checked, = (check for check in checks if check["caller_impl_hash"] == implementation)
    assert checked["call_site"] == "/canonical_body/body/call", checked
    assert checked["implementation_proof"]["ownership_query_hash"] == ownership["query_hash"], checked
    result = publish(client, selected)
    assert result["imports"] == {"stdlib:native_package": publication["version_hash"]}, result
    return queries, result, {
        "implementation": implementation,
        "provider": provider,
        "cleanup": ownership["selected_cleanup"],
        "ownership_query_hash": ownership["query_hash"],
        "assembly_query_hash": proven["native"]["query_hash"],
    }


def build_input(client, package, level, expected=None):
    arguments = {"target": "linux-x86_64", "package_name": OWNER, "optimize": level == 3,
                 "expected_version_hash": package["version_hash"], "expected_imports": package["imports"]}
    if expected is not None:
        arguments["expected_build_inputs"] = expected
    return client.call("build_package", arguments)


def observe(work, level, artifact, implementation):
    symbol = f"llmlang_source_{implementation}"
    assert artifact["exports"] == {EXPORT: symbol}, artifact
    source = work / f"stdin_o{level}.rs"
    source.write_text(f"""
use llmlang_native::{symbol} as stdin;
extern "C" {{ fn fcntl(fd: i32, command: i32, ...) -> i32; }}
fn flags(fd: i32) -> i32 {{ unsafe {{ fcntl(fd, 1) }} }}
fn main() {{
    let original = flags(0);
    assert!(original >= 0);
    if std::env::args().nth(1).as_deref() == Some("write-only") {{
        assert!(matches!(stdin(), Ok(Err(_))));
    }} else {{
        let owned = stdin().unwrap().ok().expect("owned stdin");
        let duplicate = owned.__llmlang_resource_get() as i32;
        assert!(duplicate > 2);
        assert_eq!(flags(duplicate), 1);
        drop(owned);
        assert_eq!(flags(duplicate), -1);
        assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(9));
    }}
    assert_eq!(flags(0), original);
}}
""", encoding="utf-8")
    executable = source.with_suffix("")
    compile_rust(work, level, source, executable, "--extern", f"llmlang_native={artifact['artifact']}")
    with open(os.devnull, "rb") as input_stream:
        subprocess.run([executable], stdin=input_stream, check=True, timeout=15)
    with open(os.devnull, "wb") as input_stream:
        subprocess.run([executable, "write-only"], stdin=input_stream, check=True, timeout=15)


def stored_frames(path, table, rows):
    records = frames((path / f"{table}.dump").read_bytes())
    by_digest = {record[8:40]: record for record in records}
    assert len(by_digest) == len(records) == len(rows), (table, path)
    return {key: by_digest[canonical_row_digest(key, logical_dump_row(row))]
            for key, row in rows.items()}


def replace_unified_table(package, table, records):
    entries = []
    for digest, offset in sorted(projected_index(records).items()):
        encoded_offset = bytearray((16,))
        while offset >= 128:
            encoded_offset.append(offset & 127 | 128)
            offset >>= 7
        encoded_offset.append(offset)
        entry = protobuf_field(1, bytes.fromhex(digest)) + encoded_offset
        entries.append(protobuf_field(1, entry))
    (package / f"{table}.dump").write_bytes(MAGIC + b"".join(records))
    (package / f"{table}.index.pb").write_bytes(b"".join(entries))


def reject_changed_stdin_obligation(client, work, path, tables, implementation):
    """Keep the semantic publication and change only its stored caller evidence."""
    obligations = "verification_obligations"
    runs = "verification_runs"
    original, = (logical_dump_row(row) for row in tables[obligations].values()
                 if row["kind"] == "call_compatibility" and row["callerImplHash"] == implementation)
    old_key = original.pop("obligation_hash")
    original_records = stored_frames(path, obligations, tables[obligations])
    del original_records[old_key]
    surviving_runs = stored_frames(path, runs, tables[runs])
    for key, row in tables[runs].items():
        if row["obligationHash"] == old_key:
            del surviving_runs[key]

    # Derive a valid new obligation key and row digest for stale context. The
    # selected manifest and VersionHash exclude both verification tables.
    context = original["verification_context_hash"]
    changed = ("0" if context[0] != "0" else "1") + context[1:]
    new_key, new_record = verification_obligation_record(
        {**original, "verification_context_hash": changed},
    )
    assert new_key != old_key and new_key not in original_records
    before = client.call("inspect_spg", {})["packages"]
    assert all(package["name"] != OWNER for package in before), before
    for label, records, message in (
        ("removed", original_records,
         "ordinary bootstrap stdin requires its exact export, import and one stored obligation"),
        ("rekeyed", {**original_records, new_key: new_record},
         "call obligations disagree with the resolved source"),
    ):
        modified = work / f"stdin-obligation-{label}"
        shutil.copytree(path, modified)
        replace_unified_table(modified, obligations, [records[key] for key in sorted(records)])
        replace_unified_table(modified, runs, [surviving_runs[key] for key in sorted(surviving_runs)])
        error = client.call("import_package", {"path": str(modified)}, succeeds=False)
        assert (error["code"], error["message"]) == ("ValidationFailed", message), error
        assert client.call("inspect_spg", {})["packages"] == before, (label, before)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("receipt_directory", type=Path, help="regenerate_linux_io.py output")
    parser.add_argument("--output", type=Path, help="retain the verified publication and receipt")
    args = parser.parse_args()
    root = args.receipt_directory.resolve()
    receipt = json.loads((root / "replay.json").read_text())
    assert receipt["schema"] == "llmlang-linux-io-regeneration/v2" and receipt["target"] == TARGET
    sources = archive_sources()
    with TemporaryDirectory(prefix="bootstrap-current-stdio-preflight-") as work:
        results = {}
        publications = {}
        archives = {}
        for backend in ("file", "sqlite"):
            directory = Path(work) / f"witness-{backend}"
            directory.mkdir()
            with session(args.server.resolve(), Path(work) / backend, backend) as client:
                comparisons, package, proof = check_backend(client, root, receipt, sources)
                receipts = {level: build_input(client, package, level)["build_inputs"] for level in (0, 3)}
                path = clean_git_package(directory / "git", package)
                tables = client.call("inspect_spg", {"package_name": OWNER, "mode": "raw"})["tables"]
            with session(args.server.resolve(), Path(work) / f"cold-{backend}", backend) as client:
                import_receipt(client, root, receipt)
                reject_changed_stdin_obligation(client, directory, path, tables, proof["implementation"])
                imported = client.call("import_package", {"path": str(path)})
                assert imported["version_hash"] == package["version_hash"], imported
                for level, expected in receipts.items():
                    artifact = build_input(client, package, level, expected)
                    bindings = {entry["impl_hash"] for entry in artifact["build_inputs"]["bindings"]}
                    assert {proof["implementation"], proof["provider"], proof["cleanup"]} <= bindings, artifact
                    observe(directory, level, artifact, proof["implementation"])
            archives[backend] = path
            publications[backend] = {
                "version_hash": package["version_hash"], "imports": package["imports"],
                "build_inputs": receipts, "stdin": proof,
                "archive_files": {str(file.relative_to(path)): sha256(file.read_bytes()).hexdigest()
                                  for file in path.rglob("*") if file.is_file()},
            }
            results[backend] = {"comparisons": comparisons, "stdin": proof["implementation"],
                                "version": package["version_hash"]}
        assert results["file"] == results["sqlite"], results
        history = {"verification_runs.dump", "verification_runs.index.pb"}
        archive_files = {backend: details.pop("archive_files") for backend, details in publications.items()}
        assert publications["file"] == publications["sqlite"], publications
        assert {name: digest for name, digest in archive_files["file"].items() if name not in history} == {
            name: digest for name, digest in archive_files["sqlite"].items() if name not in history
        }
        if args.output is not None:
            if args.output.exists():
                raise ValueError(f"output already exists: {args.output}")
            args.output.parent.mkdir(parents=True, exist_ok=True)
            with TemporaryDirectory(dir=args.output.parent, prefix=".bootstrap-stdin-") as staging:
                staged = Path(staging) / "verified"
                shutil.copytree(archives["file"], staged / "packages" / OWNER)
                retained = {
                    "schema": "llmlang-bootstrap-stdin-regeneration/v1",
                    "target": TARGET, "publication": publications["file"],
                    "archive_files": archive_files, "observed": results,
                }
                (staged / "replay.json").write_text(json.dumps(retained, indent=2, sort_keys=True) + "\n",
                                                  encoding="utf-8")
                staged.rename(args.output)
        print(json.dumps(results, sort_keys=True))


if __name__ == "__main__":
    main()
