"""Cold-replay all four ordinary bootstrap stdio forwards."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_current_frame_preflight_e2e import (
    EMPTY, TARGET, import_receipt, retain_interfaces, retain_types,
)
from active_linux_open_acquisition_e2e import compile_rust
from bootstrap_current_dependency_e2e import publication_graph, restore
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from bootstrap_spg_framing_e2e import (
    MAGIC, canonical_row_digest, frames, logical_dump_row, projected_index, protobuf_field,
    verification_obligation_record,
)
from mcp_e2e import local, scope
from unified_cycle_e2e import publish, verify
from unified_first_block_e2e import package_tables
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply


OWNER = "bootstrap_scalar_stdio"
NAMES = ("stdin", "stdout", "read", "write_all")
OPERANDS = {"stdin": "", "stdout": "", "read": "file, dst", "write_all": "file, src"}


def archive_sources():
    archive = Path(__file__).resolve().parent / "fixtures" / OWNER
    rows = json.loads((archive / "functions.json").read_text())
    return {
        name: next(row["canonicalBody"] for row in rows
                   if f"stdlib::io::{name}(" in row["canonicalBody"])
        for name in NAMES
    }


def author_forwards(client, publication, tables, sources):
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

    ordinary = {}
    public = []
    for name in NAMES:
        interface = interfaces[f"stdlib.io.{name}"]
        signature = tables["function_signatures"][interface["functionSignatureHash"]]["functionSignatureContent"]
        operation = {"op": "put_function", "id": name, "signature": signature,
                     "canonical_body": sources[name], "provided_contract": EMPTY, **TARGET}
        ordinary[name] = operation
        refuse(f"{name}-wrong-target", {**operation, "arch": "aarch64"})
        args = OPERANDS[name]
        refuse(f"{name}-rewrap-result", {**operation, "canonical_body": f"{{ Ok(stdlib::io::{name}({args})?) }}"})
        if name == "read":
            for label, changed in (
                ("swapped", "dst, file"), ("shared", "file, &dst"),
                ("suffix", "file, &mut dst[1..]"),
            ):
                refuse(f"read-{label}", {**operation, "canonical_body": f"{{ stdlib::io::read({changed}) }}"})
        if name == "write_all":
            for label, changed in (
                ("swapped", "src, file"), ("mutable-reborrow", "file, &mut src"),
                ("suffix", "file, &src[1..]"),
            ):
                refuse(f"write-all-{label}", {**operation, "canonical_body": f"{{ stdlib::io::write_all({changed}) }}"})
    staged = apply(client, workspace, "ordinary-bootstrap-stdio", list(ordinary.values()))
    implementations = staged["identities"]
    assert set(implementations) == set(NAMES)
    unbound = client.call("commit_workspace", scope(staged), succeeds=False)
    assert "package must select an export or entry point" in unbound["message"], unbound
    for name, implementation in implementations.items():
        entry = apply(client, staged, f"{name}-entry-point", [{
            "op": "set_entry_point", "implementation": implementation, "expected_implementation": None,
        }], succeeds=False)
        assert f"bootstrap {name} requires an ordinary library binding" in entry["message"], entry
        api = f"{name}_api"
        public.extend([{
            "op": "put_interface", "id": api, "name": f"{OWNER}.{name}",
            "signature": ordinary[name]["signature"], "public_contract": EMPTY,
        }, {"op": "bind", "interface": local(api), "implementation": implementation,
            "expected_implementation": None, **TARGET}])
    selected = apply(client, staged, "bind-ordinary-bootstrap-stdio", public)
    before_rebind = client.call("inspect_workspace", address)
    stdout_api = selected["identities"]["stdout_api"]
    swapped = apply(client, selected, "stdout-cannot-bind-stdin-provider", [{
        "op": "bind", "interface": stdout_api, "implementation": implementations["stdin"],
        "expected_implementation": implementations["stdout"], **TARGET,
    }], succeeds=False)
    assert "requires its exact Linux contract and ordinary binding" in swapped["message"], swapped
    assert client.call("inspect_workspace", address) == before_rebind
    tails = client.call("inspect_spg", inspection)["tables"]["functions"]
    selected = apply(client, selected, "same-stdio-explicit-returns", [
        {**operation, "canonical_body": f"{{ return stdlib::io::{name}({args}); }}"}
        for name, operation in ordinary.items()
        for args in (OPERANDS[name],)
    ])
    assert selected["identities"] == implementations, selected
    functions = client.call("inspect_spg", inspection)["tables"]["functions"]
    assert set(functions) == set(implementations.values()), functions
    assert functions == tails, (functions, tails)
    verified = verify(client, selected)
    verified_report = verified["report"]["report"]
    proofs = {}
    for name, implementation in implementations.items():
        assert verified_report[f"bootstrap_{name}_native_source"] == "CHECKED_CONDITIONAL", verified_report
        proven = verified_report[f"bootstrap_{name}"][implementation]
        if name == "read":
            interface = interfaces["stdlib.io.read"]
            provider, = (entry["impl_hash"] for entry in publication["build_inputs"]["O0"]["bindings"]
                         if entry["interface_hash"] == interface["interfaceHash"])
            borrow = proven["borrowed_transfer"]
            assert borrow["provider"] == provider and borrow["file_record"] == records["File"], borrow
            assert borrow["result"] == "unchanged_nested_result" and borrow["errno_frame"] == "unproved", borrow
            assert borrow["required_contract_hash"] == interface["publicContractHash"] != EMPTY, borrow
            assert borrow["operands"] == [{"parameter": 0, "loan": "exclusive_file"},
                                          {"parameter": 1, "loan": "entire_exclusive_slice"}], borrow
            assert proven["native"]["caller_edge"]["callee_impl_hash"] == provider, proven
            assert proven["native"]["caller_edge"]["required_contract_hash"] == borrow["required_contract_hash"], proven
            assert proven["native"]["status"] == "CHECKED_ASSEMBLED_TAIL", proven
            checked, = (check for check in verified["dependency_upgrade"]["checks"]
                        if check["caller_impl_hash"] == implementation)
            assert checked["call_site"] == "/canonical_body/body/call", checked
            assert checked["implementation_proof"]["read_query_hash"] == borrow["query_hash"], checked
            assert checked["refinement_proof"] == "identical_selected_read_prefix", checked
            proofs[name] = {"implementation": implementation, "provider": provider,
                            "reader_edge": borrow["reader_edge"]["callee_impl_hash"],
                            "primitive_edge": borrow["primitive_edge"]["callee_impl_hash"],
                            "read_query_hash": borrow["query_hash"],
                            "assembly_query_hash": proven["native"]["query_hash"]}
            continue
        if name == "write_all":
            interface = interfaces["stdlib.io.write_all"]
            provider, = (entry["impl_hash"] for entry in publication["build_inputs"]["O0"]["bindings"]
                         if entry["interface_hash"] == interface["interfaceHash"])
            borrow = proven["borrowed_transfer"]
            assert borrow["provider"] == provider and borrow["file_record"] == records["File"], borrow
            assert borrow["transfer_error_record"] == records["TransferError"], borrow
            assert borrow["operands"] == [{"parameter": 0, "loan": "exclusive_file"},
                                          {"parameter": 1, "loan": "entire_shared_slice"}], borrow
            assert borrow["returns"] == ["outer_error", "typed_transfer_error", "unit_success"], borrow
            assert borrow["result"] == "unchanged_nested_result", borrow
            assert borrow["borrowed_owner"] == "retained_by_caller", borrow
            assert borrow["wrapper_cleanup_attempts"] == 0 and borrow["termination"] == "unproved", borrow
            assert borrow["required_contract_hash"] == interface["publicContractHash"] == EMPTY, borrow
            assert borrow["loop_edge"].get("binding") is None, borrow
            assert proven["native"]["caller_edge"]["callee_impl_hash"] == provider, proven
            assert proven["native"]["caller_edge"]["required_contract_hash"] == EMPTY, proven
            assert proven["native"]["status"] == "CHECKED_ASSEMBLED_TAIL", proven
            checked, = (check for check in verified["dependency_upgrade"]["checks"]
                        if check["caller_impl_hash"] == implementation)
            assert checked["call_site"] == "/canonical_body/body/call", checked
            assert checked["refinement_proof"] == "identical_empty_contract", checked
            assert checked["implementation_proof"]["write_query_hash"] == borrow["query_hash"], checked
            proofs[name] = {
                "implementation": implementation, "provider": provider, "cleanup": borrow["cleanup"],
                "loop_edge": borrow["loop_edge"]["callee_impl_hash"],
                "writer_edge": borrow["writer_edge"]["callee_impl_hash"],
                "primitive_edge": borrow["primitive_edge"]["callee_impl_hash"],
                "write_query_hash": borrow["query_hash"], "assembly_query_hash": proven["native"]["query_hash"],
            }
            continue
        ownership = proven["ownership"]
        assert ownership["scope"] == "normal_returns" and ownership["record_impl_hash"] == records["File"], ownership
        assert [(entry["channel"], entry["ownership"]["returned_owner"]) for entry in ownership["returns"]] == [
            ("outer_error", False), ("typed_io_error", False), ("owned_file", True),
        ], ownership
        assert all(entry["ownership"]["wrapper_cleanup_attempts"] == 0 for entry in ownership["returns"]), ownership
        if name == "stdout":
            assert (ownership["standard_descriptor"], ownership["requested_access"]) == (1, 1), ownership
        assert proven["native"]["status"] == "CHECKED_ASSEMBLED_TAIL", proven
        interface = interfaces[f"stdlib.io.{name}"]
        provider, = (entry["impl_hash"] for entry in publication["build_inputs"]["O0"]["bindings"]
                     if entry["interface_hash"] == interface["interfaceHash"])
        assert ownership["provider"] == provider and proven["native"]["caller_edge"]["callee_impl_hash"] == provider, proven
        assert proven["native"]["caller_edge"]["required_contract_hash"] == EMPTY, proven
        checked, = (check for check in verified["dependency_upgrade"]["checks"]
                    if check["caller_impl_hash"] == implementation)
        assert checked["call_site"] == "/canonical_body/body/call", checked
        assert checked["implementation_proof"]["ownership_query_hash"] == ownership["query_hash"], checked
        proofs[name] = {"implementation": implementation, "provider": provider,
                        "cleanup": ownership["selected_cleanup"], "ownership_query_hash": ownership["query_hash"],
                        "assembly_query_hash": proven["native"]["query_hash"]}
    assert proofs["stdin"]["provider"] != proofs["stdout"]["provider"]
    assert proofs["stdin"]["cleanup"] == proofs["stdout"]["cleanup"]
    result = publish(client, selected)
    assert result["imports"] == {"stdlib:native_package": publication["version_hash"]}, result
    assert proofs["write_all"]["cleanup"] == proofs["stdout"]["cleanup"]
    return result, proofs


def build_input(client, package, level, expected=None):
    arguments = {"target": "linux-x86_64", "package_name": OWNER, "optimize": level == 3,
                 "expected_version_hash": package["version_hash"], "expected_imports": package["imports"]}
    if expected is not None:
        arguments["expected_build_inputs"] = expected
    return client.call("build_package", arguments)


def observe(work, level, artifact, name, implementation):
    symbol = f"llmlang_source_{implementation}"
    assert artifact["exports"][f"{OWNER}.{name}"] == symbol, artifact
    descriptor = 0 if name == "stdin" else 1
    source = work / f"{name}_o{level}.rs"
    source.write_text(f"""
use llmlang_native::{symbol} as acquire;
extern "C" {{ fn fcntl(fd: i32, command: i32, ...) -> i32; }}
fn flags(fd: i32) -> i32 {{ unsafe {{ fcntl(fd, 1) }} }}
fn main() {{
    let original = flags({descriptor});
    assert!(original >= 0);
    if std::env::args().nth(1).as_deref() == Some("incompatible-mode") {{
        assert!(matches!(acquire(), Ok(Err(_))));
    }} else {{
        let owned = acquire().unwrap().ok().expect("owned standard stream");
        let duplicate = owned.__llmlang_resource_get() as i32;
        assert!(duplicate > 2);
        assert_eq!(flags(duplicate), 1);
        drop(owned);
        assert_eq!(flags(duplicate), -1);
        assert_eq!(std::io::Error::last_os_error().raw_os_error(), Some(9));
    }}
    assert_eq!(flags({descriptor}), original);
}}
""", encoding="utf-8")
    executable = source.with_suffix("")
    compile_rust(work, level, source, executable, "--extern", f"llmlang_native={artifact['artifact']}")
    for valid in (True, False):
        reads = (name == "stdin") == valid
        with open(os.devnull, "rb" if reads else "wb") as stream:
            arguments = [executable] if valid else [executable, "incompatible-mode"]
            subprocess.run(arguments, **{name: stream}, check=True, timeout=15)


def observe_read(work, level, artifact, reader, stdin):
    """Check real successful prefix, empty input and EOF on the linked wrapper."""
    symbol = f"llmlang_source_{reader}"
    acquire = f"llmlang_source_{stdin}"
    assert artifact["exports"][f"{OWNER}.read"] == symbol, artifact
    source = work / f"read_o{level}.rs"
    source.write_text(f"""
use llmlang_native::{{{symbol} as read, {acquire} as acquire}};
fn main() {{
    let mut file = acquire().unwrap().ok().expect("owned stdin");
    let mut buffer = [0xa5; 5];
    assert_eq!(format!("{{:?}}", read(&mut file, &mut []).unwrap().unwrap()), "EmptyRequest");
    assert_eq!(format!("{{:?}}", read(&mut file, &mut buffer).unwrap().unwrap()), "Bytes(2)");
    assert_eq!(buffer, [b'x', b'y', 0xa5, 0xa5, 0xa5]);
    assert_eq!(format!("{{:?}}", read(&mut file, &mut buffer).unwrap().unwrap()), "Eof");
    assert_eq!(buffer, [b'x', b'y', 0xa5, 0xa5, 0xa5]);
}}
""", encoding="utf-8")
    executable = source.with_suffix("")
    compile_rust(work, level, source, executable, "--extern", f"llmlang_native={artifact['artifact']}")
    subprocess.run([executable], input=b"xy", check=True, timeout=15)


def observe_write_all(work, level, artifact, writer, stdin, stdout):
    """Observe the exact shared bytes and borrowed owner on returning Linux paths."""
    symbol = f"llmlang_source_{writer}"
    source = work / f"write_all_o{level}.rs"
    assert artifact["exports"][f"{OWNER}.write_all"] == symbol, artifact
    source.write_text(f"""
use llmlang_native::{{
    {symbol} as write_all, llmlang_source_{stdin} as acquire_input,
    llmlang_source_{stdout} as acquire_output,
}};
extern "C" {{ fn fcntl(fd: i32, command: i32, ...) -> i32; }}
fn flags(fd: i32) -> i32 {{ unsafe {{ fcntl(fd, 1) }} }}
fn main() {{
    let mut input = acquire_input().unwrap().ok().expect("owned stdin");
    let mut output = acquire_output().unwrap().ok().expect("owned stdout");
    let input_fd = input.__llmlang_resource_get() as i32;
    let output_fd = output.__llmlang_resource_get() as i32;
    let bytes = [0, 255, b'x', b'y', 0];
    assert!(matches!(write_all(&mut output, &[]), Ok(Ok(()))));
    assert!(matches!(write_all(&mut output, &bytes), Ok(Ok(()))));
    assert_eq!(bytes, [0, 255, b'x', b'y', 0]);
    let error = write_all(&mut input, &bytes).unwrap().err().expect("read-only File failure");
    assert_eq!(error.transferred, 0);
    assert_eq!(format!("{{:?}}", error.cause), "InvalidAccess");
    assert_eq!(input.__llmlang_resource_get() as i32, input_fd);
    assert_eq!(output.__llmlang_resource_get() as i32, output_fd);
    assert_eq!(flags(input_fd), 1);
    assert_eq!(flags(output_fd), 1);
    drop(input);
    drop(output);
    assert_eq!(flags(input_fd), -1);
    assert_eq!(flags(output_fd), -1);
    assert!(flags(0) >= 0 && flags(1) >= 0);
}}
""", encoding="utf-8")
    executable = source.with_suffix("")
    compile_rust(work, level, source, executable, "--extern", f"llmlang_native={artifact['artifact']}")
    observed = subprocess.run([executable], input=b"", capture_output=True, check=True, timeout=15)
    assert observed.stdout == bytes([0, 255, ord("x"), ord("y"), 0]), observed
    assert not observed.stderr, observed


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


def reject_changed_forward_obligation(client, work, path, tables, implementation):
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
         "ordinary bootstrap forward requires its exact export, import and one stored obligation"),
        ("rekeyed", {**original_records, new_key: new_record},
         "call obligations disagree with the resolved source"),
    ):
        modified = work / f"forward-obligation-{label}"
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
    parser.add_argument("--current-catalogs", type=Path, nargs=2, metavar=("FILE", "SQLITE"),
                        help="independent combined bootstrap catalogs. Use the reviewed I/O receipt as a stale pin")
    parser.add_argument("--output", type=Path, help="retain the verified publication and receipt")
    args = parser.parse_args()
    root = args.receipt_directory.resolve()
    receipt = json.loads((root / "replay.json").read_text())
    assert receipt["schema"] == "llmlang-linux-io-regeneration/v2" and receipt["target"] == TARGET
    stores = ("file", "sqlite")
    catalogs = (dict(zip(stores, map(publication_graph, args.current_catalogs), strict=True))
                if args.current_catalogs else {})

    def restore_stdlib(client, backend):
        if not catalogs:
            return receipt["publications"]["stdlib"], import_receipt(client, root, receipt)
        graph = catalogs[backend]
        restore(client, {name: graph[name] for name in ("builtin", "syscalls", "stdlib")})
        return graph["stdlib"], package_tables(client, "stdlib")

    sources = archive_sources()
    with TemporaryDirectory(prefix="bootstrap-current-stdio-preflight-") as work:
        results = {}
        publications = {}
        archives = {}
        for backend in stores:
            directory = Path(work) / f"witness-{backend}"
            directory.mkdir()
            with session(args.server.resolve(), Path(work) / backend, backend, shutdown_timeout=60) as client:
                stdlib, retained = restore_stdlib(client, backend)
                if catalogs:
                    reviewed_stdlib = receipt["publications"]["stdlib"]["version_hash"]
                    assert reviewed_stdlib != stdlib["version_hash"]
                    request = {"target": "linux-x86_64", "package_name": "stdlib",
                               "expected_version_hash": stdlib["version_hash"], "expected_imports": stdlib["imports"]}
                    builds = {f"O{level}": client.call("build_package", {
                        **request, "optimize": level == 3,
                    })["build_inputs"] for level in (0, 3)}
                    stdlib = {**stdlib, "build_inputs": builds}
                package, proofs = author_forwards(client, stdlib, retained, sources)
                receipts = {level: build_input(client, package, level)["build_inputs"] for level in (0, 3)}
                path = clean_git_package(directory / "git", package)
                tables = client.call("inspect_spg", {"package_name": OWNER, "mode": "raw"})["tables"]
            with session(args.server.resolve(), Path(work) / f"cold-{backend}", backend, shutdown_timeout=60) as client:
                restore_stdlib(client, backend)
                for name, proof in proofs.items():
                    controls = directory / name
                    controls.mkdir()
                    reject_changed_forward_obligation(client, controls, path, tables, proof["implementation"])
                imported = client.call("import_package", {"path": str(path)})
                assert all(imported[key] == package[key] for key in ("version_hash", "imports")), imported
                cold = package_tables(client, OWNER)
                assert cold["functions"] == tables["functions"]
                wire = archived_function_rows(path)
                for level, expected in receipts.items():
                    artifact = build_input(client, package, level, expected)
                    check_source_identities(cold, artifact["build_inputs"], wire)
                    if catalogs:
                        stale = client.call("build_package", {
                            "target": "linux-x86_64", "package_name": OWNER, "optimize": level == 3,
                            "expected_version_hash": package["version_hash"],
                            "expected_imports": {"stdlib:native_package": reviewed_stdlib},
                        }, succeeds=False)
                        assert stale["code"] == "MissingDependency" and "recorded build inputs" in stale["message"], stale
                    bindings = {entry["impl_hash"] for entry in artifact["build_inputs"]["bindings"]}
                    assert set(artifact["exports"]) == {f"{OWNER}.{name}" for name in NAMES}
                    for name, proof in proofs.items():
                        assert {proof["implementation"], proof["provider"]} <= bindings, artifact
                        if name == "read":
                            assert {proof["reader_edge"], proof["primitive_edge"]} <= bindings, artifact
                            observe_read(directory, level, artifact, proof["implementation"], proofs["stdin"]["implementation"])
                        elif name == "write_all":
                            assert {proof[key] for key in ("cleanup", "writer_edge", "primitive_edge")} <= bindings, artifact
                            observe_write_all(directory, level, artifact, proof["implementation"],
                                              proofs["stdin"]["implementation"], proofs["stdout"]["implementation"])
                        else:
                            assert proof["cleanup"] in bindings, artifact
                            observe(directory, level, artifact, name, proof["implementation"])
            archives[backend] = path
            publications[backend] = {
                "version_hash": package["version_hash"], "imports": package["imports"],
                "build_inputs": receipts, "named_rows": wire, **proofs,
                "archive_files": {str(file.relative_to(path)): sha256(file.read_bytes()).hexdigest()
                                  for file in path.rglob("*") if file.is_file()},
            }
            results[backend] = {"version": package["version_hash"],
                                **{name: proof["implementation"] for name, proof in proofs.items()}}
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
            with TemporaryDirectory(dir=args.output.parent, prefix=".bootstrap-stdio-") as staging:
                staged = Path(staging) / "verified"
                shutil.copytree(archives["file"], staged / "packages" / OWNER)
                retained = {
                    "schema": "llmlang-bootstrap-stdio-forward-regeneration/v1",
                    "target": TARGET, "publication": publications["file"],
                    "archive_files": archive_files, "observed": results,
                }
                (staged / "replay.json").write_text(json.dumps(retained, indent=2, sort_keys=True) + "\n",
                                                  encoding="utf-8")
                staged.rename(args.output)
        print(json.dumps(results, sort_keys=True))


if __name__ == "__main__":
    main()
