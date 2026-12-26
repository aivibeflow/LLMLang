"""Build and run the draft native packages through an independent MCP client."""

import argparse
import fcntl
import os
from pathlib import Path
import re
import resource
import runpy
import shutil
import signal
import subprocess
import sys
import tempfile
from unittest.mock import patch

import json

from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
from mcp_upgrade_e2e import snapshot_id
from owned_iterator_filter import check_filter
from owned_iterator_zip import check_zip
from libc_fixtures import export, publish_package
from stdlib_io_packages import (
    ITER_BODY, NEXT_BODY, POSITION_BODY, POSITION_ITER_BODY,
    ITER_MUT_BODY, iter_declarations, iter_mut_declarations, next_declarations, position_declarations,
    SPLIT_BODY, split_declarations,
)
import run_timing
from atomic_target import check_atomics
from byte_prefix_target import check_byte_prefix
from join_bytes_target import check_byte_join
from to_vec_target import check_to_vec
from decimal_target import check_decimal
from host_threads_target import check_host_threads
from owned_text_target import check_owned_text
from owned_utf8_target import check_owned_utf8
from stdlib_io_fixtures import check_mediated_sync_read, check_stdio_fixture
from syscall_file_abi_target import check_syscall_file_abi
from syscalls_package import CLONE_X86_64_VERSION, publish_clone_x86_64
from errno_message_target import check_errno_message

DRAFT = Path(__file__).resolve().parents[3]
EXAMPLES = DRAFT / "examples"
PACKAGES = DRAFT / "packages"
NATIVE_EXPORT = re.compile(r"pub unsafe fn llmlang_syscall_(\w+)__[0-9a-f]{64}\s*\(")
FILE_LIMIT = 4096
CLI_CASES = (
    DRAFT.parent / "research/language-design/PROTOTYPES/CLI-WORKLOADS-01/run.py"
)


def read_package(path):
    return {file.relative_to(path).as_posix(): file.read_bytes()
            for file in sorted(path.rglob("*")) if file.is_file()}


def selected_exports(files):
    version = json.loads(files["package.json"])["selection"]["version"]
    version_row, = (row for row in json.loads(files["versions.json"]) if row["version"] == version)
    names = {row["interfaceHash"]: row["name"] for row in json.loads(files["interfaces.json"])}
    rows = [row for row in json.loads(files["bindings.json"])
            if row["versionHash"] == version_row["versionHash"]]
    return {names[row["interfaceHash"]]: row["implHash"]
            for target in (("", ""), ("x86_64", ""), ("", "linux"), ("x86_64", "linux"))
            for row in rows if (row["arch"], row["os"]) == target}


def execute(artifact, *arguments, data=b"", errno=None, stdout=subprocess.PIPE, preexec_fn=None):
    result = subprocess.run(
        [artifact, *arguments], input=data, stdout=stdout, stderr=subprocess.PIPE,
        preexec_fn=preexec_fn, timeout=10,
    )
    expected = b"" if errno is None else f"Error: Kernel(Errno({errno}))\n".encode()
    assert result.stderr == expected, result
    return result.returncode, result.stdout


def limit_file_size():
    signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
    resource.setrlimit(resource.RLIMIT_FSIZE, (FILE_LIMIT, FILE_LIMIT))


def check_stdlib_write_progress(client, directory, stdlib):
    body = r"""{
        let options = record::stdlib::OpenOptions {
            access: constant::stdlib::FileAccess::WriteOnly,
            creation: constant::stdlib::FileCreation::OpenExisting,
            truncate: false, append: true,
        };
        let mut file = match stdlib::io::open(b"limited-append", options) {
            Ok(file) => file,
            Err(_) => return 1,
        };
        match stdlib::io::write_all(&mut file, b"\x00\xffXY") {
            Ok(()) => return 2,
            Err(progress) => {
                match progress.cause {
                    constant::stdlib::IoError::Other => (),
                    _ => return 3,
                }
                if progress.transferred != 2u64 { return 4; }
            }
        }
        0
    }"""
    program = publish_package(client.call, "stdlib_write_progress", {"stdlib": stdlib}, [
        *export("main", "() -> ExitStatus", body),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ])
    initial = b"p" * (FILE_LIMIT - 2)
    for optimize in (False, True):
        built = client.call("build_package", {
            "snapshot_id": program["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        level = "O3" if optimize else "O0"
        work = Path(directory, f"stdlib-write-progress-{level}")
        work.mkdir()
        destination = work / "limited-append"
        destination.write_bytes(initial)
        # RLIMIT_FSIZE allows a two-byte short write. Retrying at the
        # limit fails with EFBIG, mapped to Other by the public Linux API.
        subprocess.run([built["artifact"]], cwd=work, preexec_fn=limit_file_size,
                       check=True, timeout=10)
        assert destination.read_bytes() == initial + b"\x00\xff", level


def check_stdlib_read_interruption(client, directory, stdlib):
    from c_import_target import binding, declaration, make_archive
    from stdlib_io_fixtures import check_interrupted_stdin

    body = r"""{
        if TEST_PACKAGE::install_signal(0i32) != 0i32 { return 8; }
        let mut input = match stdlib::io::stdin() {
            Ok(input) => input,
            Err(_) => return 1,
        };
        let mut output = match stdlib::io::stdout() {
            Ok(output) => output,
            Err(_) => return 2,
        };
        let mut bytes = [33u8; 6];
        match stdlib::io::read(&mut input, &mut bytes[1usize..5usize]) {
            Err(constant::stdlib::IoError::Interrupted) => (),
            _ => return 3,
        }
        if bytes[0usize] != 33u8 || bytes[1usize] != 33u8 || bytes[2usize] != 33u8
            || bytes[3usize] != 33u8 || bytes[4usize] != 33u8 || bytes[5usize] != 33u8 {
            return 4;
        }
        match stdlib::io::write_all(&mut output, b"R") {
            Ok(()) => (),
            Err(_) => return 5,
        }
        match stdlib::io::read_exact(&mut input, &mut bytes[1usize..5usize]) {
            Ok(()) => (),
            Err(_) => return 6,
        }
        if bytes[0usize] == 33u8 && bytes[1usize] == 0u8 && bytes[2usize] == 255u8
            && bytes[3usize] == 88u8 && bytes[4usize] == 89u8 && bytes[5usize] == 33u8 {
            0
        } else { 7 }
    }"""
    signal_source = Path(__file__).with_name("fixtures") / "stdlib_io_signal.c"
    for optimize in (False, True):
        level = 3 if optimize else 0
        name = f"stdlib_read_interruption_o{level}"
        archive = make_archive(Path(directory), name, signal_source.read_text(),
                               "-D_POSIX_C_SOURCE=200809L", f"-O{level}")
        program = publish_package(client.call, name, {"stdlib": stdlib}, [
            declaration("install_signal", "install_io_signal_handler", archive),
            *binding("install_signal", target=True),
            *export("main", "() -> ExitStatus", body.replace("TEST_PACKAGE", name)),
            {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
        ])
        client.install_archives(archive)
        built = client.call("build_package", {
            "snapshot_id": program["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        check_interrupted_stdin(built["artifact"])


def check_stdlib_stdout_write_errors(client, stdlib):
    body = r"""{
        let mut output = match stdlib::io::stdout() {
            Ok(output) => output,
            Err(_) => return 1,
        };
        match stdlib::io::write_all(&mut output, b"") {
            Ok(()) => (),
            Err(_) => return 2,
        }
        match stdlib::io::write_all(&mut output, b"\x00\xffstdout\n") {
            Ok(()) => 0,
            Err(progress) => {
                if progress.transferred != 0u64 { return 3; }
                match progress.cause {
                    constant::stdlib::IoError::StorageFull => 4,
                    constant::stdlib::IoError::Other => 5,
                    _ => 6,
                }
            }
        }
    }"""
    program = publish_package(client.call, "stdlib_stdout_write_errors", {"stdlib": stdlib}, [
        *export("main", "() -> ExitStatus", body),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ])
    for optimize in (False, True):
        built = client.call("build_package", {
            "snapshot_id": program["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        artifact = built["artifact"]
        assert execute(artifact) == (0, b"\x00\xffstdout\n"), optimize
        with open("/dev/full", "wb") as full:
            assert execute(artifact, stdout=full) == (4, None), optimize
        read_end, write_end = os.pipe()
        os.close(read_end)
        try:
            # The generated Linux executable starts with SIGPIPE ignored.
            assert execute(artifact, stdout=write_end) == (5, None), optimize
        finally:
            os.close(write_end)


def check_stdlib_stdout_nonblocking_progress(client, stdlib):
    body = """{
        let mut output = match stdlib::io::stdout() {
            Ok(output) => output,
            Err(_) => return 1,
        };
        let mut bytes = [90u8; 8192];
        bytes[0usize] = 0u8;
        bytes[4095usize] = 255u8;
        bytes[4096usize] = 88u8;
        match stdlib::io::write_all(&mut output, &bytes) {
            Ok(()) => 0,
            Err(progress) => {
                if progress.transferred != 4096u64 { return 2; }
                match progress.cause {
                    constant::stdlib::IoError::Other => 3,
                    _ => 4,
                }
            }
        }
    }"""
    program = publish_package(client.call, "stdlib_stdout_nonblocking_progress", {"stdlib": stdlib}, [
        *export("main", "() -> ExitStatus", body),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ])
    payload = b"\x00" + b"Z" * 4094 + b"\xffX" + b"Z" * 4095
    for optimize in (False, True):
        built = client.call("build_package", {
            "snapshot_id": program["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        artifact = built["artifact"]
        assert execute(artifact) == (0, payload), optimize

        # Keep the reader open without draining it. The first write fills the
        # one-page pipe and the next returns EAGAIN before further progress.
        read_end, write_end = os.pipe2(os.O_NONBLOCK)
        with os.fdopen(read_end, "rb") as reader:
            try:
                assert fcntl.fcntl(write_end, fcntl.F_SETPIPE_SZ, 4096) == 4096
                assert execute(artifact, stdout=write_end) == (3, None), optimize
            finally:
                os.close(write_end)
            assert reader.read() == payload[:4096], optimize


def check_calculator(artifact):
    corpus = runpy.run_path(str(CLI_CASES))
    cases = [case for case in corpus["CASES"] if case.program == "calculator"]
    cases.extend([
        corpus["calculation"]("calculator-buffer-boundary", b" " * 4094 + b"12 + 30\n", b"42\n"),
        corpus["calculation"]("calculator-first-record", b"20 / 4\n1 / 0\n", b"5\n"),
        corpus["calculation"]("calculator-split-expression", b"1 +\n2\n", stderr=b"invalid input\n"),
    ])
    for case in cases:
        result = corpus["run_case"]([artifact], case)
        assert (result.returncode, result.stdout, result.stderr) == (
            0 if case.success else 1, case.stdout, case.stderr,
        ), (case.identifier, result)
    with open("/dev/full", "wb") as full:
        assert execute(artifact, data=b"1 + 2\n", stdout=full) == (1, None)


def check_balance_transfer(artifact):
    maximum = 2**64 - 1
    cases = [
        ((100, 50, 30), 0, "committed", (70, 80, 1)),
        ((30, 50, 30), 0, "committed", (0, 80, 1)),
        ((20, 50, 30), 1, "insufficient funds", (20, 50, 0)),
        ((100, maximum, 1), 1, "balance overflow", (100, maximum, 0)),
        ((0, maximum, 1), 1, "insufficient funds", (0, maximum, 0)),
        ((maximum, 1, 1), 0, "committed", (maximum - 1, 2, 1)),
        (("00100", 50, "030"), 0, "committed", (70, 80, 1)),
    ]
    for arguments, status, outcome, (source, destination, count) in cases:
        expected = f"{outcome} {source} {destination} {count}\n".encode()
        assert execute(artifact, *map(str, arguments)) == (status, expected), arguments
        assert source + destination == int(arguments[0]) + int(arguments[1]), arguments

    for arguments in (("100", "50", "0"), ("-1", "50", "1"),
                      ("100", str(maximum + 1), "1"), ("100", "50"),
                      ("100", "50", "30", "1"), ("", "50", "1")):
        result = subprocess.run([artifact, *arguments], capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (
            2, b"", b"invalid input\n",
        ), arguments
    with open("/dev/full", "wb") as full:
        assert execute(artifact, "100", "50", "30", stdout=full) == (2, None)


def check_imported_managed_proof(client, snapshot, files, fixture):
    selected = selected_exports(files)
    name, implementation = next((name, pin) for name, pin in selected.items()
                                if name.rsplit(".", 1)[-1] == "transfer_guarded")
    uri = f"llmlang://snapshot/{snapshot}/object"
    original = read_object(client, f"{uri}/functions/{implementation}")["row"]
    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    replay = client.call("verify_workspace", scope(workspace))
    assert replay["report"]["ok"], replay
    report = replay["report"]["report"]
    checks = [row for row in report["managed_region_checks"] if row["implementation_hash"] == implementation]
    assert {row["phase"] for row in checks} == {"admission", "arithmetic", "publication"}, checks
    assert all(row["status"] == "VERIFIED" and row["role_mapping"] == {
        "source": "source", "destination": "destination", "journal": "journal",
    } for row in checks), checks
    (domain, kind, layout), = {(row["contract_hash"], row["type_hash"], row["layout_hash"]) for row in checks}
    body, = [row for row in report["checks"]
             if report["identities"][row["function"]]["implementation_hash"] == implementation]
    assert body["body"] == "verified" and body["refinement"] == "verified", body
    assert body["managed_publication"] == {
        "contract_hash": domain, "type_hash": kind, "layout_hash": layout, "verified": True,
    }, body
    domain_row = read_object(client, f"{uri}/contracts/{domain}")["row"]
    state_signature = domain_row["state_signature"]
    assert state_signature["compatibility"] == "static", state_signature
    roles = {role["name"]: role["shape"]["struct_impl_hash"] for role in state_signature["roles"]}
    ledger = read_object(client, f"{uri}/structure_layouts/{layout}")["row"]["layout_descriptor"]["fields"]
    assert roles["source"] == roles["destination"] != roles["journal"], roles
    assert ledger["source"]["layout_hash"] == ledger["destination"]["layout_hash"], ledger
    for role, declaration in roles.items():
        nested = read_object(client, f'{uri}/structure_layouts/{ledger[role]["layout_hash"]}')["row"]
        assert nested["struct_impl_hash"] == declaration, nested

    interface, = [row["interfaceHash"] for row in json.loads(files["interfaces.json"]) if row["name"] == name]
    version = json.loads(files["package.json"])["selection"]["version"]
    target = {"arch": original["arch"], "os": original["os"]}
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "rebind-imported-guarded-transfer", [
            {"op": "set_version", "version": f"{version}-bad-journal", "expected_version": version},
            {"op": "put_function", "id": "bad_credit", "signature": "(amount: I64) -> Bool",
             "canonical_body": fixture["guarded_transfer_body"](domain, kind, "0i64"),
             "provided_contract": original["provided_contract_hash"], **target},
            {"op": "bind", "interface": interface, "implementation": local("bad_credit"),
             "expected_implementation": implementation, **target},
        ]))
    changed = edited["identities"]["bad_credit"]
    rejected = client.call("verify_workspace", scope(edited))
    failure_report = rejected["report"]["report"]
    assert failure_report["status"] == "REJECTED", rejected
    body, = [row for row in failure_report["checks"]
             if failure_report["identities"][row["function"]]["implementation_hash"] == changed]
    assert body["body"] == "conditional" and not body["managed_publication"]["verified"], body
    failures = rejected["failures"]
    assert failures and all(failure["kind"] == "managed-publication-rejected"
                            for failure in failures), rejected
    for failure in failures:
        evidence = failure["evidence"]
        assert evidence["implementation_hash"] == changed and evidence["phase"] == "publication", evidence
        assert (evidence["contract_hash"], evidence["type_hash"], evidence["layout_hash"]) == (domain, kind, layout)
        amount = evidence["arguments"]["amount"]
        assert 1 <= amount <= 100, evidence
        assert evidence["before"] == {
            "source.balance": 100, "destination.balance": 50,
            "journal.entries": 0, "journal.debit": 0, "journal.credit": 0,
        }, evidence
        assert evidence["after"] == {
            "source.balance": 100 - amount, "destination.balance": 50 + amount,
            "journal.entries": 1, "journal.debit": amount, "journal.credit": 0,
        }, evidence
    refused = client.call("commit_workspace", scope(edited), succeeds=False)
    assert refused["code"] == "VerificationFailed" and refused["verification"]["failures"] == failures, refused
    current = client.call("inspect_workspace", {"workspace_id": edited["workspace_id"]})
    assert current["revision"] == edited["revision"] and current["snapshot_id"] is None, current


def check_exact_balance_entry_point(client, snapshot, example_files):
    name = json.loads(example_files["package.json"])["name"]
    entry = selected_exports(example_files)[f"{name}.main"]
    provider, = (row for row in json.loads(example_files["functions.json"]) if row["implHash"] == entry)
    signature, = (row["functionSignatureContent"] for row in json.loads(example_files["function_signatures.json"])
                  if row["functionSignatureHash"] == provider["functionSignatureHash"])
    assert signature == "(args: LaunchArgs) -> ExitStatus", signature
    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    view = {"workspace_id": workspace["workspace_id"]}
    before = client.call("inspect_workspace", view)
    target = {"arch": "x86_64", "os": "linux"}
    operations = [
        {"op": "put_contract", "id": "startup", "rules": []},
        {"op": "put_function", "id": "entry", "signature": signature, "canonical_body": "{ 0i32 }",
         "provided_contract": local("startup"), **target},
        {"op": "put_interface", "id": "main", "name": "main", "public_contract": local("startup")},
        {"op": "bind", "interface": local("main"), "implementation": local("entry"),
         "expected_implementation": None, **target},
    ]
    # The body is only a startup-signature witness. It never runs.
    implicit = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "ordinary-main", operations,
    ), succeeds=False)
    assert implicit["code"] == "ValidationFailed" and "unsupported exact-layout function type" in implicit["message"], implicit
    explicit = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "explicit-entry", [
            *operations,
            {"op": "set_entry_point", "implementation": local("entry"), "expected_implementation": None},
        ],
    ), succeeds=False)
    assert (explicit["code"], explicit["message"]) == (
        "InvalidArguments", "operation requires an unsupported exact-layout capability",
    ), explicit
    assert client.call("inspect_workspace", view) == before


def check_managed_balance_transfer(executable, root, exact=False):
    if exact:
        root = root / "managed-balance-exact-example"
        root.mkdir()
    example = EXAMPLES / "0010-balance-transfer"
    fixture = runpy.run_path(str(Path(__file__).with_name("historical") / "managed.py"))
    with server(executable, root / "managed-balance-author") as author:
        committed, result_revision = fixture["publish"](author.call, exact=exact)
    for mode in ("guarded", "symbolic"):
        with server(executable, root / f"managed-balance-{mode}-refusal") as author, \
                run_timing.step("scenario", f"managed-balance/{mode}-proof-refusal"):
            rejected_scope, ids = fixture["author"](author.call, exact=exact, **{f"inject_{mode}_failure": True})
            rejected = author.call("verify_workspace", rejected_scope)
            assert rejected["report"]["report"]["status"] == "REJECTED", rejected
            failures = rejected["failures"]
            assert len(failures) == 2, failures
            for failure in failures:
                row = failure["evidence"]
                assert failure["kind"] == "managed-publication-rejected" and row["phase"] == "publication", failure
                assert row["implementation_hash"] == ids[f"transfer_{mode}"], row
                assert row["contract_hash"] == ids["guarded_domain"], row
                assert row["struct_impl_hash"] == ids["guarded_ledger"], row
                if exact:
                    assert row["type_hash"] == ids["guarded_ledger_type"], row
                    assert row["layout_hash"] == ids["guarded_ledger_layout"], row
                arguments = row["arguments"]
                amount = arguments["amount"]
                source, destination = (100, 50) if mode == "guarded" else (
                    arguments["source"], arguments["destination"],
                )
                assert 1 <= amount <= 100 and 100 <= source <= 2**63 - 1, row
                assert 0 <= destination <= 2**63 - 101, row
                assert row["before"] == {"source.balance": source, "destination.balance": destination,
                                         "journal.entries": 0, "journal.debit": 0, "journal.credit": 0}, row
                assert row["after"] == {"source.balance": source - amount, "destination.balance": destination + amount,
                                        "journal.entries": 1, "journal.debit": amount, "journal.credit": 0}, row
            if exact and mode == "guarded":
                report = rejected["report"]["report"]
                body, = (row for row in report["checks"]
                         if report["identities"][row["function"]]["implementation_hash"] == ids["transfer_guarded"])
                assert body["body"] == "conditional" and not body["managed_publication"]["verified"], body
            failed_commit = author.call("commit_workspace", rejected_scope, succeeds=False)
            assert failed_commit["code"] == "VerificationFailed", failed_commit
            assert failed_commit["verification"]["failures"] == failures, failed_commit

    if exact:
        with server(executable, root / "managed-balance-function-contract-refusal") as author:
            rejected_scope, ids = fixture["author"](author.call, exact=True, inject_guarded_contract_failure=True)
            rejected = author.call("verify_workspace", rejected_scope)
            report = rejected["report"]["report"]
            assert all(row["status"] == "VERIFIED" for row in report["managed_region_checks"]), report
            body, = (row for row in report["checks"]
                     if report["identities"][row["function"]]["implementation_hash"] == ids["transfer_guarded"])
            assert body["managed_publication"]["verified"], body
            failure, = rejected["failures"]
            assert failure["kind"] == "body-postcondition", failure
            witness = failure["evidence"]
            assert witness["arguments"] == {"amount": 100} and witness["observed_outcome"]["value"] is True, witness
            failed_commit = author.call("commit_workspace", rejected_scope, succeeds=False)
            assert failed_commit["code"] == "VerificationFailed", failed_commit
            assert failed_commit["verification"]["failures"] == rejected["failures"], failed_commit

    package = Path(committed["package_path"])
    original = read_package(package)
    import_path = package
    if exact:
        import_path = root / "managed-wire-package"
        import_path.mkdir()
        for filename, contents in original.items():
            if filename.endswith((".dump", ".index.json")) or filename in {"manifest.json", "package.json"}:
                (import_path / filename).write_bytes(contents)
    input_bytes = read_package(import_path)
    probe = root / "managed-journal.c"
    probe.write_text('''
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>

int main(void)
{
    struct TRANSFER_RESULT committed = llmlang_c_managed_transfer(100, 50, 30, false);
    assert(committed.llmlang_field_status == 0);
    assert(committed.llmlang_field_source == 70 && committed.llmlang_field_destination == 80);
    assert(committed.llmlang_field_entries == 1);
    assert(committed.llmlang_field_debit == 30 && committed.llmlang_field_credit == 30);

    struct TRANSFER_RESULT refused = llmlang_c_managed_transfer(100, 50, 30, true);
    assert(refused.llmlang_field_status == 4);
    assert(refused.llmlang_field_source == 100 && refused.llmlang_field_destination == 50);
    assert(refused.llmlang_field_entries == 0);
    assert(refused.llmlang_field_debit == 0 && refused.llmlang_field_credit == 0);

    for (int64_t amount = 1; amount <= 100; ++amount)
        assert(llmlang_c_managed_transfer_guarded(amount));
    assert(!llmlang_c_managed_transfer_guarded(INT64_MIN));
    assert(!llmlang_c_managed_transfer_guarded(0));
    assert(!llmlang_c_managed_transfer_guarded(101));
    assert(!llmlang_c_managed_transfer_guarded(INT64_MAX));

    assert(llmlang_c_managed_transfer_symbolic(100, 0, 100));
    assert(llmlang_c_managed_transfer_symbolic(INT64_MAX, INT64_MAX - 100, 100));
    assert(llmlang_c_managed_transfer_symbolic(101, 200, 17));
    assert(!llmlang_c_managed_transfer_symbolic(99, 0, 100));
    assert(!llmlang_c_managed_transfer_symbolic(100, -1, 100));
    assert(!llmlang_c_managed_transfer_symbolic(100, INT64_MAX - 99, 100));
    assert(!llmlang_c_managed_transfer_symbolic(100, 0, 0));
    assert(!llmlang_c_managed_transfer_symbolic(100, 0, 101));
}
''', encoding="utf-8")
    with server(executable, root / "managed-balance-builder") as builder:
        imported = builder.call("import_package", {"path": str(import_path)})
        assert imported["snapshot_id"] == committed["snapshot_id"]
        assert imported["verification_status"] == "unchecked", imported
        for optimize in (False, True):
            level = 3 if optimize else 0
            with run_timing.step("scenario", f"managed-balance/build O{level}"):
                build = builder.call("build_package", {
                    "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                    "artifact_kind": "c_shared", "optimize": optimize,
                })
            assert build["exports"] == {
                "managed_balance_transfer.transfer": "llmlang_c_managed_transfer",
                "managed_balance_transfer.transfer_guarded": "llmlang_c_managed_transfer_guarded",
                "managed_balance_transfer.transfer_symbolic": "llmlang_c_managed_transfer_symbolic",
            }
            compile_args = [
                "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                "-include", build["header"], f"-DTRANSFER_RESULT=llmlang_record_{result_revision}",
            ]
            cli = root / "managed-transfer"
            journal_check = root / "managed-journal"
            for source, binary in ((example / "managed_cli.c", cli), (probe, journal_check)):
                with run_timing.step("compiler", f"managed-balance/{source.name} O{level}"):
                    subprocess.run([*compile_args, source, build["artifact"], "-o", binary],
                                   check=True, timeout=30)
            run_timing.scenario(check_balance_transfer, cli)
            with run_timing.step("scenario", f"managed-balance/journal-rollback-and-guarded O{level}"):
                assert execute(journal_check) == (0, b"")
        if exact:
            check_exact_balance_entry_point(builder, imported["snapshot_id"], read_package(example))
            check_imported_managed_proof(builder, imported["snapshot_id"], original, fixture)
    assert read_package(import_path) == input_bytes
    assert read_package(package) == original


def check_managed_driver_bundle(executable, root):
    work = root / "managed-driver-bundle"
    work.mkdir()
    script = Path(__file__).with_name("historical") / "build_managed.py"
    publications = []

    for level in (0, 3):
        author_state = work / f"author-O{level}"
        build_state = work / f"build-O{level}"
        output = work / f"bundle-O{level}"
        command = [sys.executable, "-B", script, "--author-state", author_state,
                   "--build-state", build_state, "--output", output]
        if level == 3:
            command.append("--optimize")
        with server(executable, author_state), server(executable, build_state):
            built = subprocess.run(command, capture_output=True, text=True, timeout=180)
            assert built.returncode == 0, built.stderr
            if level == 0:
                refused = subprocess.run(command, capture_output=True, text=True, timeout=10)
                assert refused.returncode == 1 and "Output directory already exists" in refused.stderr, refused
        result = json.loads(built.stdout)
        assert result["target"] == "linux-x86_64" and result["optimize"] == (level == 3), result
        assert re.fullmatch(r"[0-9a-f]{64}", result["snapshot_id"]), result
        assert re.fullmatch(r"[0-9a-f]{64}", result["result_type"]), result
        package_file, = (author_state / "packages" / "managed_balance_transfer").glob("*/package.json")
        published = read_package(package_file.parent)
        binary = {name: data for name, data in published.items()
                  if name in {"manifest.json", "package.json"} or name.endswith((".dump", ".index.json"))}
        assert read_package(Path(result["package"])) == binary
        metadata = json.loads(published["package.json"])
        assert metadata.pop("snapshot_id") == result["snapshot_id"], metadata
        # Receipt timestamps belong to each verified snapshot. Compare the stable
        # binary package tables and obligation outcomes across isolated authors.
        source = {name: data for name, data in published.items()
                  if not name.startswith("verification_runs.")
                  and (name == "manifest.json" or name.endswith((".dump", ".index.json")))}
        outcomes = sorted((row["obligationHash"], row["status"])
                          for row in json.loads(published["verification_runs.json"]))
        assert source and outcomes
        publications.append((result["result_type"], metadata, source, outcomes))
        library = Path(result["library"])
        program = Path(result["executable"])
        assert library.parent == program.parent == output and library.is_file(), result
        dynamic = subprocess.check_output(["readelf", "-d", program], text=True)
        assert f"Shared library: [{library.name}]" in dynamic and "[$ORIGIN]" in dynamic, dynamic
        relocated = output.rename(work / f"relocated O{level}")
        with patch.dict(os.environ):
            os.environ.pop("LD_LIBRARY_PATH", None)
            run_timing.scenario(check_balance_transfer, relocated / program.name)
        if level == 0:
            replay_package = relocated / "package"
            replay_snapshot = result["snapshot_id"]
            replay_type = result["result_type"]

    assert publications[0] == publications[1], "Isolated exact publications differ in source, type pins, or proof outcomes"
    replay_input = read_package(replay_package)
    replay_command = [sys.executable, "-B", script, "--package", replay_package]

    for level in (0, 3):
        build_state = work / f"replay-O{level}"
        output = work / f"replayed-O{level}"
        command = [*replay_command, "--snapshot-id", replay_snapshot, "--build-state", build_state, "--output", output]
        if level == 3:
            command.append("--optimize")
        with server(executable, build_state):
            replay = subprocess.run(command, capture_output=True, text=True, timeout=180)
        assert replay.returncode == 0, replay.stderr
        result = json.loads(replay.stdout)
        assert (result["snapshot_id"], result["result_type"], result["optimize"]) == (
            replay_snapshot, replay_type, level == 3,
        ), result
        assert read_package(Path(result["package"])) == replay_input
        run_timing.scenario(check_balance_transfer, result["executable"])

    build_state = work / "replay-refused"
    output = work / "refused-replay"
    with patch.dict(os.environ, Z3=str(work / "missing-z3")), server(executable, build_state):
        wrong = subprocess.run([*replay_command, "--snapshot-id", "0" * 64, "--build-state", build_state,
                                "--output", output], capture_output=True, text=True, timeout=30)
        assert wrong.returncode == 1 and "did not preserve the requested snapshot" in wrong.stderr, wrong
        refused = subprocess.run([*replay_command, "--snapshot-id", replay_snapshot, "--build-state", build_state,
                                  "--output", output], capture_output=True, text=True, timeout=180)
    assert refused.returncode == 1 and "verify_workspace: ToolError: Z3 is required" in refused.stderr, refused
    assert not output.exists() and not list(work.glob(".managed-transfer-*")), list(work.iterdir())
    assert read_package(replay_package) == replay_input

    author_state = work / "publish-refused-author"
    build_state = work / "publish-refused-build"
    output = work / "refused-first-build"
    with server(executable, author_state):
        with patch.dict(os.environ, Z3=str(work / "missing-z3")), server(executable, build_state):
            refused = subprocess.run([
                sys.executable, "-B", script, "--author-state", author_state,
                "--build-state", build_state, "--output", output,
            ], capture_output=True, text=True, timeout=180)
    assert refused.returncode == 1 and "verify_workspace: ToolError: Z3 is required" in refused.stderr, refused
    published, = (author_state / "packages" / "managed_balance_transfer").glob("*/package.json")
    assert re.fullmatch(r"[0-9a-f]{64}", json.loads(published.read_text())["snapshot_id"])
    assert not output.exists() and not list(work.glob(".managed-transfer-*")), list(work.iterdir())


def check_executable(artifact, debug, freestanding):
    assert debug.is_file() and debug.parent == artifact.parent
    sections = subprocess.check_output(["readelf", "-SW", artifact], text=True)
    assert ".debug_info" not in sections and ".symtab" not in sections, sections
    debug_sections = subprocess.check_output(
        ["readelf", "-SW", debug], stderr=subprocess.PIPE, text=True,
    )
    assert ".debug_info" in debug_sections and ".symtab" in debug_sections, debug_sections
    link = subprocess.check_output(["readelf", "-p", ".gnu_debuglink", artifact])
    assert os.fsencode(debug.name) in link, link
    if freestanding:
        headers = subprocess.check_output(["readelf", "-lW", artifact], text=True)
        assert "INTERP" not in headers and "DYNAMIC" not in headers, headers
        symbols = subprocess.check_output(["readelf", "-sW", debug], text=True)
        assert re.search(r"\b_start$", symbols, re.M) and "lang_start_internal" not in symbols


STDLIB_SOURCE_EXPORTS = {
    "stdlib.is_ascii_digit", "stdlib.is_empty", "stdlib.ok", "stdlib.and_then",
    "stdlib.position", "stdlib.position_iter",
    "stdlib.checked_add", "stdlib.checked_sub", "stdlib.checked_mul", "stdlib.next",
    "stdlib.unsigned_abs",
    "stdlib.iter", "stdlib.iter_mut", "stdlib.zip", "stdlib.split", "stdlib.filter",
    "stdlib.append_byte", "stdlib.append_bytes", "stdlib.join",
    "stdlib.to_vec", "stdlib.extend_from_slice", "stdlib.push_value",
    "stdlib.first_byte", "stdlib.cstring_from_bytes",
    "stdlib.to_owned", "stdlib.push_str", "stdlib.push_char", "stdlib.to_string",
    "stdlib.decimal_digits", "stdlib.write_decimal_digits", "stdlib.write_decimal",
}
RETIRED_IO_EXPORTS = {"builtin.write", "builtin.file_open", "builtin.file_read",
                      "builtin.file_write", "builtin.file_seek", "builtin.file_close",
                      "builtin.cstring_from_bytes", "builtin.push", "builtin.push_str",
                      "builtin.to_owned", "builtin.to_string", "builtin.errno_message"}


def check_library_cases(artifact, body, directory, name):
    harness = Path(directory, f"{name}.rs")
    harness.write_text("fn main() {\n" + body + "}\n")
    program = Path(directory, name)
    subprocess.run(
        [os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--crate-name", name.replace("-", "_"),
         "--extern", f"llmlang_native={artifact}", "-o", program, harness],
        check=True, timeout=30,
    )
    assert execute(program) == (0, b"")



def check_slice_split(client):
    def author(version, source):
        workspace = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        operations = [
            {"op": "set_version", "version": version, "expected_version": None},
            *next_declarations(),
            *split_declarations(source),
        ]
        return scope(client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], version, operations,
        )))

    def split_checks(report):
        return [check for check in report["sequence_checks"]
                if check["predicate"] == "splits_slice(value, predicate)"]

    accepted = author("split-segments", SPLIT_BODY)
    report = client.call("verify_workspace", accepted)["report"]
    assert report["ok"] and report["report"]["status"] == "VERIFIED", report
    checks = split_checks(report["report"])
    assert {check["kind"] for check in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(check["status"] == "VERIFIED" and "primitive_assumptions" not in check for check in checks), checks
    stdlib = client.call("commit_workspace", accepted)

    for name, incorrect in (
        ("wrong-element", SPLIT_BODY.replace("predicate(&value[end])", "predicate(&value[end + 1])")),
        ("skip-scan", SPLIT_BODY.replace("end = end + 1", "end = end + 2")),
        ("wrong-tail", SPLIT_BODY.replace("value[start..length]", "value[start + 1..length]")),
        ("repeat-tail", SPLIT_BODY.replace("done = true", "done = false")),
    ):
        result = client.call("commit_workspace", author(f"split-{name}", incorrect), succeeds=False)
        assert result["code"] == "VerificationFailed", result
        checks = split_checks(result["verification"]["report"]["report"])
        assert checks and all(check["status"] == "UNKNOWN" and
                              check["reason"] == "a verification condition has a countermodel" for check in checks), checks

    # Build a caller that holds two shared outputs and a mutable capture.
    program = publish_package(client.call, "slicesplitborrows", {"stdlib": stdlib}, export(
        "slicesplitborrows.main", "() -> ExitStatus", """{
    let input = [0u16, 1, 0];
    let mut calls = 0u32;
    {
        let mut pieces = stdlib::split(input, |&item| {
            calls += 1;
            item == 0
        });
        let first = stdlib::next(pieces);
        let second = stdlib::next(pieces);
        let _retained = (first, second);
    }
    let _observations = calls;
    0
}""",
    ))
    client.call("build_package", {
        "snapshot_id": program["snapshot_id"], "target": "linux-x86_64",
    })

    escaping = publish_package(client.call, "escapingsplitpredicate", {"stdlib": stdlib}, export(
        "escapingsplitpredicate.main", "() -> ExitStatus", """{
    let values = [1u8];
    let mut pieces = {
        let mut calls = 0u8;
        stdlib::split(values, |_| { calls = calls + 1; false })
    };
    if stdlib::next(pieces) == Some(&values[..]) { 0 } else { 1 }
}""",
    ))
    result = client.call("build_package", {
        "snapshot_id": escaping["snapshot_id"], "target": "linux-x86_64",
    }, succeeds=False)
    assert result["code"] == "BuildFailed" and "E0597" in result["message"], result


def check_shared_slice_cursor(client):
    def author(version, source):
        workspace = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        operations = [
            {"op": "set_version", "version": version, "expected_version": None},
            *next_declarations(),
            *iter_declarations(source),
        ]
        return scope(client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], version, operations,
        )))

    correct = author("shared-slice-cursor", ITER_BODY)
    report = client.call("verify_workspace", correct)["report"]
    assert report["ok"] and report["report"]["status"] == "VERIFIED", report
    checks = [check for check in report["report"]["sequence_checks"]
              if check["predicate"] == "enumerates_slice(value)"]
    assert {check["kind"] for check in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(check["status"] == "VERIFIED" and "primitive_assumptions" not in check for check in checks), checks
    stdlib = client.call("commit_workspace", correct)

    for name, incorrect in (
        ("shared-slice-skipped-index", ITER_BODY.replace("index + 1", "index + 2")),
        ("shared-slice-wrong-item", ITER_BODY.replace("value[index]", "value[index + 1]")),
    ):
        result = client.call("commit_workspace", author(name, incorrect), succeeds=False)
        assert result["code"] == "VerificationFailed", result
        checks = [check for check in result["verification"]["report"]["report"]["sequence_checks"]
                  if check["predicate"] == "enumerates_slice(value)"]
        assert checks and all(check["status"] == "UNKNOWN" and
                              check["reason"] == "a verification condition has a countermodel" for check in checks), checks

    def build(name, body, *, succeeds=True):
        package = publish_package(client.call, name, {"stdlib": stdlib}, export(
            f"{name}.main", "() -> ExitStatus", body,
        ))
        return client.call("build_package", {
            "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=succeeds)

    # Both yielded references must survive a subsequent call on the cursor.
    build("sharedslicecursor", """{
    let words = [7u16, 8u16, 9u16];
    let mut items = stdlib::iter(words);
    let first = stdlib::next(items);
    let second = stdlib::next(items);
    let _retained = (first, second);
    0
}""")

    escaping = build("escapingslicecursor", """{
    let mut escaped = {
        let source = [1u8, 2u8];
        stdlib::iter(source)
    };
    if stdlib::next(escaped) == Some(&1u8) { 0 } else { 1 }
}""", succeeds=False)
    assert escaping["code"] == "BuildFailed" and "E0597" in escaping["message"], escaping


def check_mutable_cursor(client):
    def author(version, body):
        workspace = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        operations = [
            {"op": "set_version", "version": version, "expected_version": None},
            *iter_mut_declarations(body),
            *next_declarations(),
        ]
        return scope(client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], version, operations,
        )))

    correct = author("mutable-cursor-checked", ITER_MUT_BODY)
    report = client.call("verify_workspace", correct)["report"]
    assert report["ok"] and report["report"]["status"] == "VERIFIED", report
    checks = [
        check for check in report["report"]["sequence_checks"]
        if check["predicate"] == "enumerates_mut_slice(value)"
    ]
    assert {check["kind"] for check in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(check["status"] == "VERIFIED" and "primitive_assumptions" not in check for check in checks), checks
    stdlib = client.call("commit_workspace", correct)

    for name, body in (
        ("lost-tail", ITER_MUT_BODY.replace("remaining = Some(tail);", "remaining = None;")),
        ("lost-item", ITER_MUT_BODY.replace("Some(item)", "None")),
    ):
        edited = author(f"mutable-cursor-{name}", body)
        rejected = client.call("commit_workspace", edited, succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        report = rejected["verification"]["report"]["report"]
        assert report["status"] == "UNKNOWN" and any(
            check["predicate"] == "enumerates_mut_slice(value)"
            and check.get("reason") == "a verification condition has a countermodel"
            for check in report["sequence_checks"]
        ), report

    def build(name, body, *, succeeds=True):
        package = publish_package(client.call, name, {"stdlib": stdlib}, export(
            f"{name}.main", "() -> ExitStatus", body,
        ))
        return client.call("build_package", {
            "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=succeeds)

    # A caller can keep disjoint exclusive yields live at the same time.
    build("mutableslicecursor", """{
    let mut bytes = [0u8, 0u8];
    let mut cursor = stdlib::iter_mut(bytes);
    if let Some(first) = stdlib::next(cursor) {
        if let Some(second) = stdlib::next(cursor) {
            *second = 2;
            *first = 1;
        }
    }
    0
}""")

    overlapping = build("overlappingcursor", """{
    let mut bytes = [0u8, 0u8];
    let mut cursor = stdlib::iter_mut(bytes);
    let Some(first) = stdlib::next(cursor) else { return 1; };
    let other = &mut bytes[0];
    *first = 1;
    *other = 2;
    0
}""", succeeds=False)
    assert overlapping["code"] == "BuildFailed" and "E0499" in overlapping["message"], overlapping

    escaping = build("escapingmutableslicecursor", """{
    let mut cursor = {
        let mut source = [1u8, 2u8];
        stdlib::iter_mut(source)
    };
    let Some(item) = stdlib::next(cursor) else { return 1; };
    *item = 3;
    0
}""", succeeds=False)
    assert escaping["code"] == "BuildFailed" and "E0597" in escaping["message"], escaping

    escaped_item = build("escapingmutableitem", """{
    let item = {
        let mut source = [1u8];
        let mut cursor = stdlib::iter_mut(source);
        let Some(item) = stdlib::next(cursor) else { return 1; };
        item
    };
    *item = 3;
    0
}""", succeeds=False)
    assert escaped_item["code"] == "BuildFailed" and "E0597" in escaped_item["message"], escaped_item


def check_disjoint_slice_borrows(client):
    def build(name, body, *, succeeds=True):
        package = publish_package(client.call, name, {}, export(
            f"{name}.main", "() -> ExitStatus", body,
        ))
        return client.call("build_package", {
            "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=succeeds)

    program = build("disjointslices", """{
    let mut bytes = [0u8, 0u8, 0u8, 0u8];
    match slice::split_at_mut(&mut bytes, 2) {
        Some((left, right)) => {
            let (first, tail) = match slice::split_first_mut(left) {
                Some(parts) => parts,
                None => return 1,
            };
            let second = match slice::split_first_mut(tail) {
                Some((item, _)) => item,
                None => return 2,
            };
            *first = 1;
            *second = 2;
            right[0] = 3;
            right[1] = 4;
        },
        None => return 3,
    }
    if bytes != [1u8, 2u8, 3u8, 4u8] { return 4; }
    match slice::split_at_mut(&mut bytes, 0) {
        Some((left, right)) => {
            if slice::len(left) != 0 || slice::len(right) != 4 { return 5; }
        },
        None => return 6,
    }
    match slice::split_at_mut(&mut bytes, 4) {
        Some((left, right)) => {
            if slice::len(left) != 4 || slice::len(right) != 0 { return 7; }
            if let Some(_) = slice::split_first_mut(right) { return 8; }
        },
        None => return 9,
    }
    match slice::split_at_mut(&mut bytes, 5) {
        Some(_) => return 10,
        None => {},
    }
    0
}""")
    assert execute(program["artifact"]) == (0, b"")

    overlapping = build("overlappingslices", """{
    let mut bytes = [0u8, 0u8];
    let (left, right) = match slice::split_at_mut(&mut bytes, 1) {
        Some(parts) => parts,
        None => return 1,
    };
    let (first, _) = match slice::split_first_mut(&mut bytes) {
        Some(parts) => parts,
        None => return 2,
    };
    left[0] = 1;
    right[0] = 2;
    *first = 3;
    0
}""", succeeds=False)
    assert overlapping["code"] == "BuildFailed" and "E0499" in overlapping["message"], overlapping

    escaping = build("escapingslice", """{
    let escaped = {
        let mut bytes = [1u8];
        match slice::split_first_mut(&mut bytes) {
            Some((head, _)) => head,
            None => return 1,
        }
    };
    if *escaped == 1 { 0 } else { 2 }
}""", succeeds=False)
    assert escaping["code"] == "BuildFailed" and "E0597" in escaping["message"], escaping


def check_next(client):
    def author(version, body):
        workspace = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        return scope(client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], version, [
                {"op": "set_version", "version": version, "expected_version": None},
                *next_declarations(body),
            ],
        )))

    accepted = author("next-single-event", NEXT_BODY)
    verification = client.call("verify_workspace", accepted)["report"]
    assert verification["ok"], verification
    checks = [
        check for check in verification["report"]["sequence_checks"]
        if check["predicate"] == "first_iterator_event(value)"
    ]
    assert {check["kind"] for check in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(check["status"] == "VERIFIED" and "primitive_assumptions" not in check for check in checks), checks
    stdlib = client.call("commit_workspace", accepted)

    for suffix, bad in (
        ("discards-yield", NEXT_BODY.replace("return Some(item);", "return None;")),
        ("advances-twice", NEXT_BODY.replace("return Some(item);", "continue;")),
    ):
        failure = client.call("commit_workspace", author(f"test-next-{suffix}", bad), succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        report = failure["verification"]["report"]["report"]
        assert report["status"] == "UNKNOWN" and all(
            check["reason"] == "a verification condition has a countermodel"
            for check in report["sequence_checks"]
        ), report

    # Instantiate the exported generic function with a move-only byte vector.
    caller = publish_package(client.call, "nextownedvalue", {"stdlib": stdlib}, export(
        "nextownedvalue.main", "() -> ExitStatus", """{
    let allocation: Allocation<U8> = allocation::values(0);
    let bytes = allocation::into_values(allocation);
    let mut sequence = iterator::into_iter([bytes]);
    if let Some(value) = stdlib::next(sequence) {
        let _owner: Vec<U8> = value;
    }
    0
}""",
    ))
    client.call("build_package", {"snapshot_id": caller["snapshot_id"], "target": "linux-x86_64"})


def check_position(client):
    def author_position(version, body, iterator_body=POSITION_ITER_BODY, *, dependencies=None):
        dependencies = dependencies or {}
        workspace = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        operations = [
            {"op": "set_version", "version": version, "expected_version": None},
            *({"op": "pin_dependency", "name": name, "version": pin,
               "expected_version": None} for name, pin in dependencies.items()),
            *iter_declarations(),
            *position_declarations(body, iterator_body),
        ]
        return scope(client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, version, operations,
        )))

    direct_length = POSITION_BODY
    correct = author_position("position-checked", direct_length)
    report = client.call("verify_workspace", correct)["report"]
    assert report["ok"] and report["report"]["status"] == "VERIFIED", report
    checks = [check for check in report["report"]["sequence_checks"]
              if check["predicate"].startswith("first_observation(")]
    assert {check["kind"] for check in checks} == {"body_conformance", "public_refinement"}, checks
    assert len(checks) == 4 and all(
        check["status"] == "VERIFIED" and "primitive_assumptions" not in check for check in checks
    ), checks
    stdlib = client.call("commit_workspace", correct)

    cases = (
        author_position("position-skips-element", direct_length.replace("index + 1", "index + 2")),
        author_position("position-loses-match", direct_length,
                        iterator_body=POSITION_ITER_BODY.replace("Some(index)", "None")),
    )
    for candidate in cases:
        failure = client.call("commit_workspace", candidate, succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        report = failure["verification"]["report"]["report"]
        assert report["status"] == "UNKNOWN" and sum(
            check.get("reason") == "a verification condition has a countermodel"
            for check in report["sequence_checks"]
        ) == 2, report
    # The slice and iterator interfaces accept stateful captures across a package boundary.
    caller = publish_package(client.call, "positioncheck", {"stdlib": stdlib}, export(
        "positioncheck.main", "() -> ExitStatus", """{
    let bytes = [1u16, 4u16];
    let mut hits = 0u32;
    let _slice_result = stdlib::position(bytes, |&byte| { hits += 1; byte == 4 });
    let mut values = stdlib::iter(bytes);
    let _iterator_result = stdlib::position_iter(values, |&byte| { hits += 1; byte == 4 });
    let _observations = hits;
    0
}""",
    ))
    client.call("build_package", {"snapshot_id": caller["snapshot_id"], "target": "linux-x86_64"})

    length_provider = publish_package(client.call, "slice", {}, export(
        "slice.len", "(value: ByteSlice) -> Usize", "{ 42 }",
    ))
    bound = author_position("position-bound-length", direct_length, dependencies={"slice": length_provider["version"]})
    report = client.call("verify_workspace", bound)["report"]
    assert not report["ok"] and report["report"]["status"] == "UNSUPPORTED", report

    consumer = publish_package(client.call, "slicelengthoverride", {"slice": length_provider}, export(
        "slicelengthoverride.main", "() -> ExitStatus",
        "{ if slice::len(&[0u8]) == 42 { 0 } else { 1 } }",
    ))
    executable = client.call("build_package", {
        "snapshot_id": consumer["snapshot_id"], "target": "linux-x86_64",
    })
    assert execute(executable["artifact"]) == (0, b"")


def check_slice_length(client):
    source = """{
    let mut evaluations = 0u32;
    let count = slice::len({ evaluations += 1; [1u16, 2u16] });
    if count != 2 || evaluations != 1 { return 1; }

    let mut bytes = [1u8, 2u8, 3u8];
    if slice::len(&bytes[1..]) != 2 || slice::len(&mut bytes[1..2]) != 1 ||
        slice::len(&bytes[..0]) != 0 { return 2; }

    let mut owner: Allocation<U8> = allocation::values(2);
    if let Err(_) = allocation::push(&mut owner, 255u8) { return 3; }
    let vector = allocation::into_values(owner);
    if slice::len(vector) != 1 || vector[0] != 255u8 { return 4; }

    if slice::len(args) == 3 && slice::len(args[1]) == 0 { 0 } else { 5 }
}"""
    caller = publish_package(client.call, "slicelengthprobe", {}, export(
        "slicelengthprobe.main", "(args: LaunchArgs) -> ExitStatus", source,
    ))
    executable = client.call("build_package", {
        "snapshot_id": caller["snapshot_id"], "target": "linux-x86_64",
    })
    assert execute(executable["artifact"], b"first", b"", b"\xff") == (0, b"")
    workspace = client.call("create_package", {"name": "builtin", "language_version": "2.5.8.1.1"})
    rejected = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "retired-length", [
            {"op": "set_version", "version": "test-retired-length", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "raw", "signature": "(value: ByteSlice) -> Usize",
             "canonical_body": "{ builtin__len(value) }", "provided_contract": local("plain")},
        ],
    ), succeeds=False)
    assert "builtin__len has been retired. Use slice::len" in rejected["message"], rejected


def check_pull_primitive(client):
    # The sequence proofs rely on the native callable-to-iterator operation.
    caller = publish_package(client.call, "pullprimitiveprobe", {}, export(
        "pullprimitiveprobe.main", "() -> ExitStatus", """{
    let mut calls = 0u32;
    {
        let _unused = iterator::from_fn(|| { calls += 1; Some(0u32) });
    }
    if calls != 0 { return 1; }

    let mut observed = 0u32;
    {
        let mut input = iterator::from_fn(|| {
            calls += 1;
            if calls == 1 || calls == 3 { Some(calls) } else { None }
        });
        for item in &mut input { observed = observed * 10 + item; }
        for item in &mut input { observed = observed * 10 + item; }
    }
    if calls == 4 && observed == 13 { 0 } else { 2 }
}""",
    ))
    executable = client.call("build_package", {
        "snapshot_id": caller["snapshot_id"], "target": "linux-x86_64",
    })
    assert execute(executable["artifact"]) == (0, b"")


def check_builtin(artifact, exports, directory):
    assert {
        "builtin.syscall",
        "builtin.trap",
    } <= exports.keys(), exports
    assert RETIRED_IO_EXPORTS.isdisjoint(exports), exports
    assert {"builtin.sockaddr_in_loopback", "builtin.sockaddr_in_size"}.isdisjoint(exports), exports
    check_library_cases(
        artifact,
        f"    use llmlang_native::{exports['builtin.syscall']} as syscall;\n"
        "    assert_eq!(unsafe { syscall(39, 0, 0, 0, 0, 0, 0) }, std::process::id() as isize);\n"
        "    assert_eq!(unsafe { syscall(15, 0, 0, 0, 0, 0, 0) }, -38);\n",
        directory,
        "builtin-test",
    )


def check_stdlib_source(artifact, exports, directory):
    assert STDLIB_SOURCE_EXPORTS <= exports.keys()
    collection_cases = f"""
    use llmlang_native::{exports['stdlib.is_ascii_digit']} as is_ascii_digit;
    use llmlang_native::{exports['stdlib.is_empty']} as is_empty;
    use llmlang_native::{exports['stdlib.ok']} as ok;
    use llmlang_native::{exports['stdlib.and_then']} as and_then;
    use llmlang_native::{exports['stdlib.unsigned_abs']} as unsigned_abs;
    for value in [i64::MIN, -1, 0, 1, i64::MAX] {{
        let magnitude: u64 = unsigned_abs(value);
        assert_eq!(magnitude, value.unsigned_abs());
    }}
    for value in 0..=u8::MAX {{
        assert_eq!(is_ascii_digit(value), value.is_ascii_digit());
    }}
    assert!(is_empty(&[] as &[u8]));
    assert!(!is_empty(&[0]));
    assert_eq!(ok(Ok::<_, String>(1)), Some(1));
    assert_eq!(ok(Err::<u8, _>(String::from("error"))), None);
    let item = String::from("owned");
    assert_eq!(and_then(Some(()), move |()| Some(item)), Some(String::from("owned")));
    assert_eq!(and_then(None::<u8>, |_| -> Option<u8> {{ panic!("unexpected callback") }}), None);
"""
    check_library_cases(artifact, collection_cases, directory, "stdlib-source")


def check_libm(client, directory, qemu=None):
    package = PACKAGES / "libm"
    original = read_package(package)
    primitives = client.call("import_package", {"path": str(PACKAGES / "builtin")})
    imported = client.call("import_package", {"path": str(package)})
    built = client.call("build_package", {
        "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": True,
    })
    operations = {"abs", "ceil", "copysign", "floor", "round_ties_even", "sqrt", "trunc"}
    names = operations | {
        f"{name}_{suffix}" for name in operations for suffix in ("f32", "f16", "e4m3fn", "e5m2", "f80")
    }
    aliases = {f"{name}_f64": name for name in operations}
    aliases.update({
        "fabs": "abs", "fabsf": "abs_f32", "ceilf": "ceil_f32", "copysignf": "copysign_f32",
        "floorf": "floor_f32", "roundeven": "round_ties_even", "roundevenf": "round_ties_even_f32",
        "sqrtf": "sqrt_f32", "truncf": "trunc_f32",
    })
    c_names = {"abs": "fabs", "round_ties_even": "roundeven"}
    aliases.update({f"{c_names.get(name, name)}f16": f"{name}_f16" for name in operations})
    aliases.update({f"{c_names.get(name, name)}l": f"{name}_f80" for name in operations})
    classification = {f"is_{predicate}_{kind}" for predicate in ("finite", "nan")
                      for kind in ("f32", "f64")}
    conversions = {f"{direction}_f32_{kind}" for direction in ("from", "to")
                   for kind in ("f16", "e4m3fn", "e5m2")}
    bitcasts = {f"{direction}_bits_{kind}" for direction in ("from", "to")
                for kind in ("f64", "f32", "f16", "e4m3fn", "e5m2")}
    conversions.update(("to_f64_f16", "to_f64_e5m2", "to_f64_e4m3fn", "from_f64_f16", "from_f64_e5m2", "from_f64_e4m3fn"))
    conversions.update(f"{direction}_{kind}_f80" for direction in ("from", "to")
                       for kind in ("f64", "f32", "f16", "e4m3fn", "e5m2"))
    integer_conversions = {f"{direction}_{family}{width}_f80"
                           for direction in ("from", "to", "try_to")
                           for family in ("i", "u") for width in (8, 16, 32, 64)}
    names.update(classification | conversions | integer_conversions)
    exports = built["exports"]
    simd = {f"simd_{operation}_{shape}" for shape in ("u8x16", "i16x8", "i32x4")
            for operation in ("splat", "load", "store", "add_wrap")}
    simd.update(("simd_add_sat_u8x16", "simd_add_sat_i16x8", "simd_shuffle_i32x4", "simd_extrq_u64"))
    simd.update(("simd_crc32c_u32", "simd_mul_wrap_i32x4", "simd_pshufb_u8x16",
                 "simd_shufps_bits_i32x4", "simd_haddpd_bits_i32x4"))
    assert set(exports) == {f"libm.{name}" for name in names | aliases.keys() | simd | bitcasts}, exports
    implementations = selected_exports(original)
    for alias, operation in aliases.items():
        assert implementations[f"libm.{alias}"] == implementations[f"libm.{operation}"]
        assert exports[f"libm.{alias}"] == exports[f"libm.{operation}"]
    primitive_exports = selected_exports(read_package(PACKAGES / "builtin"))
    moved = classification | conversions | bitcasts | {"sqrt_f16", "sqrt_e4m3fn", "sqrt_e5m2", "copysign_f80"}
    moved.update(integer_conversions)
    moved.update({"sqrt_f64", "sqrt_f80"})
    moved.update(f"abs_{kind}" for kind in ("f32", "f64", "f16", "e4m3fn", "e5m2", "f80"))
    assert not moved.intersection(name.removeprefix("builtin.") for name in primitive_exports)
    harness = Path(directory, "libm-test.rs")
    small_float_cases = (Path(__file__).parent / "fixtures/libm_small_float.rs").read_text(encoding="utf-8")
    harness_names = names - {"sqrt_e4m3fn", "sqrt_e5m2", "from_f64_f16", "from_f64_e4m3fn", "from_f64_e5m2"}
    imports = "\n".join(f"use llmlang_native::{exports[f'libm.{name}']} as {name};"
                        for name in sorted(harness_names) if not name.endswith("_f80"))
    imports += f"\nuse llmlang_native::{exports['libm.abs_f80']} as abs_f80;"
    classification_checks = ""
    for kind in ("f32", "f64"):
        classification_checks += f"""
    for value in [0.0, -0.0, {kind}::from_bits(1), {kind}::MAX, {kind}::MIN,
                  {kind}::INFINITY, {kind}::NEG_INFINITY, {kind}::NAN,
                  {kind}::from_bits({kind}::INFINITY.to_bits() | 1)] {{
        assert_eq!(is_finite_{kind}(value), value.is_finite());
        assert_eq!(is_nan_{kind}(value), value.is_nan());
    }}
"""
    harness.write_text(imports + "\nfn main() {\n" + classification_checks + """
    let _: fn(f32) -> f32 = sqrt_f32;
    for bits in 0u16..=u16::MAX {
        let input = llmlang_native::F16::from_bits(bits);
        assert_eq!(to_f64_f16(input).to_bits(), input.to_f64().to_bits(), "{bits:#06x}");
    }

    let e5m2_subnormal = llmlang_native::F8E5M2::from_bits(1);
    assert_eq!(to_f64_e5m2(e5m2_subnormal).to_bits(), 0x3ef0_0000_0000_0000);
    let e4m3fn_largest = llmlang_native::F8E4M3FN::from_bits(0x7e);
    assert_eq!(to_f64_e4m3fn(e4m3fn_largest), 448.0);

    for (sign_exponent, significand) in [
        (0x8000_u16, 0_u64), (0x8000, 1), (0xbfff, 0x8000_0000_0000_0000),
        (0xffff, 0x8000_0000_0000_0000), (0xffff, 0x8000_0000_0000_1234),
        (0xffff, 0xc000_0000_0000_1234), (0x7fff, 0xc000_0000_0000_1234)
    ] {
        let mut bytes = [0; 10];
        bytes[..8].copy_from_slice(&significand.to_le_bytes());
        bytes[8..].copy_from_slice(&sign_exponent.to_le_bytes());
        let value: llmlang_native::F80 = unsafe { std::mem::transmute(bytes) };
        let actual: [u8; 10] = unsafe { std::mem::transmute(abs_f80(value)) };
        bytes[9] &= 0x7f;
        assert_eq!(actual, bytes);
    }
    check_f32();
    check_small_floats();
    if let Some(expected) = std::env::args().nth(1) {
        assert_eq!(std::is_x86_feature_detected!("f16c"), expected == "f16c");
    }
    if std::is_x86_feature_detected!("f16c") {
        let mut original = 0u32;
        let mut observed = 0u32;
        let host = 0xbfc1u32;
        unsafe {
            core::arch::asm!("stmxcsr [{}]", in(reg) &mut original);
            core::arch::asm!("ldmxcsr [{}]", in(reg) &host);
        }
        let narrowed = from_f32_f16(std::hint::black_box(1.00048828125f32));
        let widened = to_f32_f16(std::hint::black_box(llmlang_native::F16::from_bits(1)));
        let rooted = sqrt_f16(std::hint::black_box(llmlang_native::F16::from_bits(0x4000)));
        unsafe {
            core::arch::asm!("stmxcsr [{}]", in(reg) &mut observed);
            core::arch::asm!("ldmxcsr [{}]", in(reg) &original);
        }
        assert_eq!(observed, host);
        assert_eq!((narrowed.to_bits(), widened.to_bits(), rooted.to_bits()),
                   (0x3c00, 0x33800000, 0x3da8));
    }
    let negative_nan = f64::from_bits(0xfff8_0000_0000_1234);
    assert_eq!(abs(negative_nan).to_bits(), 0x7ff8_0000_0000_1234);
    assert_eq!(copysign(negative_nan, 0.0).to_bits(), 0x7ff8_0000_0000_1234);
    assert_eq!(copysign(0.0, -0.0).to_bits(), (-0.0f64).to_bits());
    let _: fn(f64) -> f64 = sqrt;

    let rounding: [(fn(f64) -> f64, fn(f64) -> f64); 4] = [
        (trunc, f64::trunc), (floor, f64::floor), (ceil, f64::ceil),
        (round_ties_even, f64::round_ties_even),
    ];
    let samples = [
        0.0, -0.0, 0.5, -0.5, 1.5, -1.5, 2.5, -2.5, f64::from_bits(1),
        -f64::from_bits(1), f64::MIN_POSITIVE, f64::MAX, 4503599627370495.5,
        f64::INFINITY, f64::NEG_INFINITY, negative_nan, f64::from_bits(0x7ff0_0000_0000_0001),
    ];
    let mut bits = 123456789u64;
    let random_values = std::iter::from_fn(|| {
        bits ^= bits << 13;
        bits ^= bits >> 7;
        bits ^= bits << 17;
        Some(f64::from_bits(bits))
    });
    for value in samples.into_iter().chain(random_values.take(8192)) {
        for (actual, reference) in rounding {
            let expected = if value.is_nan() { value } else { reference(value) };
            assert_eq!(actual(value).to_bits(), expected.to_bits(), "input {:x}", value.to_bits());
        }
    }
}

fn check_f32() {
    let negative_nan = f32::from_bits(0xffc0_1234);
    assert_eq!(abs_f32(negative_nan).to_bits(), 0x7fc0_1234);
    assert_eq!(copysign_f32(negative_nan, 0.0).to_bits(), 0x7fc0_1234);
    assert_eq!(copysign_f32(0.0, -0.0).to_bits(), (-0.0f32).to_bits());

    let rounding: [(fn(f32) -> f32, fn(f32) -> f32); 4] = [
        (trunc_f32, f32::trunc), (floor_f32, f32::floor), (ceil_f32, f32::ceil),
        (round_ties_even_f32, f32::round_ties_even),
    ];
    let samples = [
        0.0, -0.0, 0.5, -0.5, 1.5, -1.5, 2.5, -2.5, f32::from_bits(1),
        -f32::from_bits(1), f32::MIN_POSITIVE, f32::MAX, 8388607.5,
        f32::INFINITY, f32::NEG_INFINITY, negative_nan, f32::from_bits(0x7f80_0001),
    ];
    let mut bits = 123456789u32;
    let random_values = std::iter::from_fn(|| {
        bits ^= bits << 13;
        bits ^= bits >> 17;
        bits ^= bits << 5;
        Some(f32::from_bits(bits))
    });
    for value in samples.into_iter().chain(random_values.take(8192)) {
        for (actual, reference) in rounding {
            let expected = if value.is_nan() { value } else { reference(value) };
            assert_eq!(actual(value).to_bits(), expected.to_bits(), "input {:x}", value.to_bits());
        }
    }
}
""" + small_float_cases, encoding="utf-8")
    tester = Path(directory, "libm-test")
    subprocess.run(
        [os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--crate-name", "libm_test",
         "--extern", f"llmlang_native={built['artifact']}", "-o", tester, harness],
        check=True, timeout=30,
    )
    assert execute(tester) == (0, b"")
    if qemu:
        for cpu, expected in (
            ("qemu64,-f16c", "baseline"),
            ("max,-avx,-f16c", "baseline"),
            ("max", "f16c"),
        ):
            subprocess.run([qemu, "-cpu", cpu, tester, expected], check=True, timeout=60)
    assembly = subprocess.check_output(["objdump", "-d", tester], text=True)
    for mnemonic in ("vcvtph2ps", "vcvtps2ph", "sqrtss"):
        assert re.search(rf"\b{mnemonic}\b", assembly), mnemonic


    workspace = client.call("create_package", {"name": "mathcheck", "language_version": "2.5.8.1.1"})
    edits = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "use-libm", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "libm", "version": imported["version"],
         "expected_version": None},
        {"op": "pin_dependency", "name": "builtin", "version": primitives["version"],
         "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
         "canonical_body": """{
    let input: U32 = 0x4180_0000u32;
    let narrow: F32 = libm::from_bits_f32(input);
    let half: F16 = libm::sqrtf16(libm::from_bits_f16(0x4400u16));
    let tiny: F8E4M3FN = libm::ceil_e4m3fn(libm::from_f32_e4m3fn(1.5));
    let wide: F8E5M2 = libm::round_ties_even_e5m2(libm::from_f64_e5m2(2.5));
    if libm::to_f64_f16(half) == 2.0
        && libm::to_bits_e4m3fn(tiny) == 0x40u8 && libm::to_f32_e5m2(wide) == 2.0
        && libm::fabsl(-2.0f80) == 2.0f80
        && slice::len([narrow]) == 1 && slice::len([half, half]) == 2 { 0 } else { 1 }
}""",
         "provided_contract": local("plain")},
        {"op": "put_interface", "id": "entry", "name": "mathcheck.main", "public_contract": local("plain")},
        {"op": "bind", "interface": local("entry"), "implementation": local("main"),
         "expected_implementation": None},
    ]))
    committed = client.call("commit_workspace", scope(edits))
    executable = client.call("build_package", {
        "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
    })
    assert execute(executable["artifact"]) == (0, b"")
    assert read_package(package) == original


def check_native_edits(client, snapshot, main, before, callees):
    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    workspace_id = workspace["workspace_id"]
    uri = f"llmlang://workspace/{workspace_id}/object/functions/{main['implHash']}"
    original = read_object(client, uri)
    pin = json.loads(before["manifest.json"])["dependencies"]["stdlib"]
    old_version = json.loads(before["package.json"])["selection"]["version"]
    set_version = {"op": "set_version", "version": "native-edit-check", "expected_version": old_version}
    unpin = {"op": "unpin_dependency", "name": "stdlib", "expected_version": pin}
    request = apply_request(workspace_id, 0, "native-edit", [set_version, unpin])
    rejected = client.call("apply_change_set", request, succeeds=False)
    assert "no interface" in rejected["message"], rejected
    assert client.call("inspect_workspace", {"workspace_id": workspace_id}) == workspace
    assert read_object(client, uri) == original

    revised = client.call("apply_change_set", {**request, "operations": [set_version]})
    assert revised["revision"] == 1 and revised["version"] == "native-edit-check", revised
    assert {link["uri"].rsplit("/", 1)[-1].replace("%3A", ":")
            for link in read_object(client, uri)["outgoing"]
            if link["relation"] == "Callee"} == callees
    assert read_object(
        client, f"llmlang://snapshot/{snapshot}/object/functions/{main['implHash']}",
    )["row"] == original["row"]
    return revised


def check_native_process_commit(client, revised, main):
    pending = client.call("commit_workspace", scope(revised), succeeds=False)
    assert pending["verification"]["report"]["report"]["status"] == "PROCESS_CASES_PENDING"
    request = {**scope(revised), "run_process_cases": True}
    verification = client.call("verify_workspace", request)["report"]["report"]
    assert verification["status"] == "TESTED_WITH_ASSUMPTIONS", verification
    primitives = {row["primitive"] for row in verification["primitive_boundaries"]
                  if row["status"] == "ASSUMED"}
    assert "builtin__syscall" in primitives and "builtin__write_utf8" not in primitives, primitives
    syscalls = {row["syscall_contract"]["entry"]["syscall"]: row
                for row in verification["syscall_boundaries"] if row["status"] == "ASSUMED"}
    assert {"fcntl", "write"} <= syscalls.keys(), syscalls
    for syscall in ("fcntl", "write"):
        boundary = syscalls[syscall]
        assert boundary["calls"], boundary
        assert all(call["caller_impl_hash"] != main["implHash"]
                   and call["callee_impl_hash"] == boundary["implementation_hash"]
                   for call in boundary["calls"]), boundary
    committed = client.call("commit_workspace", request)
    assert Path(committed["package_path"], "functions.dump").is_file()
    package = Path(committed["package_path"])
    process_attempts = {}
    for run in json.loads((package / "verification_runs.json").read_text()):
        if run["status"] in {"NOT_RUN", "PASSED"}:
            process_attempts.setdefault(run["obligationHash"], []).append(run["status"])
    assert len(process_attempts) == len(verification["process_cases"]) and all(
        sorted(attempts) == ["NOT_RUN", "PASSED", "PASSED"]
        for attempts in process_attempts.values()
    ), process_attempts
    assert client.call("inspect_workspace", {"workspace_id": revised["workspace_id"]})["state"] == "committed"


def check_syscall_contracts(client, syscall_snapshot, hello_snapshot, main, exports):
    read = exports["syscalls.read"]
    write = exports["syscalls.write"]
    workspace = client.call("open_workspace", {"snapshot_id": syscall_snapshot})
    report = client.call("verify_workspace", scope(workspace))["report"]["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED", report["status"]
    boundaries = {row["implementation_hash"]: row for row in report["syscall_boundaries"]}
    facts = {row["syscall_contract"]["entry"]["syscall"]: row["syscall_contract"]
             for row in boundaries.values() if row["status"] == "ASSUMED"}
    from syscall_coverage import check_coverage, load_registry

    registry = load_registry()
    _, missing = check_coverage(registry)
    assert not missing, missing
    assert len(boundaries) == len(facts) == 358
    assert len(report["syscall_boundaries"]) == 358
    assert all(row["status"] == "ASSUMED" for row in report["syscall_boundaries"])
    for impl, entry in registry["wrappers"].items():
        if entry["state"] == "recorded":
            assert boundaries[impl]["status"] == "ASSUMED", boundaries[impl]
            assert boundaries[impl]["syscall_contract"]["entry"] == entry
    for name, mode in (
        ("rt_sigreturn", "restore_signal_context"),
        ("vfork", "shared_stack_child"),
        ("uretprobe", "return_probe_trampoline"),
    ):
        fact = facts[name]
        outcome = fact["entry"]["outcome"]
        assert outcome["kind"] == "dedicated_continuation"
        assert outcome["mode"]["kind"] == mode
        assert outcome["availability"] == "unavailable_in_generic_adapter"
        assert ("trap_primitive_contract_hash" in fact) == (name == "rt_sigreturn")
    abi = facts["getpriority"]["abi_call"]
    assert abi["word_bits"] == 64
    assert abi["number_register"] == abi["result_register"] == "rax"
    assert abi["argument_registers"] == ["rdi", "rsi", "rdx", "r10", "r8", "r9"]
    assert abi["clobbered_registers"] == ["rcx", "r11"]
    assert facts["getpriority"]["abi_error"]["min"] == -4095
    assert facts["getpriority"]["entry"]["outcome"] == {
        "kind": "value_range", "min_success": 1, "max_success": 40,
        "meaning": "kernel_nice", "can_fail": True,
    }
    assert facts["getpid"]["entry"]["outcome"]["min_success"] == 1
    assert facts["getppid"]["entry"]["outcome"]["min_success"] == 0
    assert not facts["gettid"]["entry"]["outcome"]["can_fail"]
    assert facts["getuid"]["entry"]["outcome"]["max_success"] == 2**32 - 1
    assert facts["mmap"]["entry"]["outcome"]["max_success"] == 2**56 - 1
    assert facts["exit"]["entry"]["outcome"] == {"kind": "no_normal_return"}
    assert facts["exit"]["entry"]["effects"] == ["terminate_thread"]
    assert facts["exit_group"]["entry"]["effects"] == ["terminate_thread_group"]
    for impl, access in [(read, "writable"), (write, "readable_initialized")]:
        fact = boundaries[impl]["syscall_contract"]["entry"]["outcome"]
        assert (fact["kind"], fact["max_success"]) == ("byte_count", 2147479552)
        assert (fact["count_parameter"], fact["buffer_parameter"], fact["buffer_access"]) == (
            "count", "buf", access,
        )

    hello = client.call("open_workspace", {"snapshot_id": hello_snapshot})
    report = client.call("verify_workspace", scope(hello))["report"]["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED", report
    boundary, = report["syscall_boundaries"]
    assert boundary["syscall_contract_hash"] == boundaries[write]["syscall_contract_hash"]
    call, = boundary["calls"]
    assert (call["caller_impl_hash"], call["callee_impl_hash"]) == (main["implHash"], write)
    assert call["caller_required_contract_hash"] == boundary["contract_hash"]

    syscall_version = workspace["version"]

    def rebind(version, predicate, name="write"):
        interface = f"syscalls.{name}"
        implementation = exports[interface]
        return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, version, [
            {"op": "set_version", "version": version, "expected_version": syscall_version},
            {"op": "put_contract", "id": "domain", "rules": [
                {"kind": "ensures", "predicate": predicate},
            ]},
            {"op": "put_interface", "id": "api", "name": interface,
             "public_contract": local("domain")},
            {"op": "bind", "interface": local("api"), "implementation": implementation,
             "arch": "x86_64", "os": "linux", "expected_implementation": implementation},
        ]))

    bad = rebind("v6.12-rejected-domain", "abi_result_range(-4095, 0)")
    failure = client.call("commit_workspace", scope(bad), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    verification = failure["verification"]
    assert verification["report"]["report"]["status"] == "REJECTED", verification
    rejected, = verification["failures"]
    assert rejected["kind"] == "syscall-result-domain" and rejected["contract_role"] == "public"
    assert rejected["evidence"]["counterexample"] == {"result": 1}, rejected
    assert rejected["function"]["impl_hash"] == write, rejected
    assert client.call("inspect_workspace", {"workspace_id": bad["workspace_id"]})["state"] == "open"

    workspace = client.call("open_workspace", {"snapshot_id": syscall_snapshot})
    priority = rebind("v6.12-priority-range", "abi_result_range(-4095, -1)", "getpriority")
    reply = client.call("verify_workspace", scope(priority))
    assert reply["report"]["report"]["status"] == "REJECTED", reply
    rejected, = reply["failures"]
    assert rejected["evidence"]["counterexample"] == {"result": 1}, rejected

    workspace = client.call("open_workspace", {"snapshot_id": syscall_snapshot})
    exit_range = rebind("v6.12-exit-range", "abi_result_range(0, 0)", "exit")
    report = client.call("verify_workspace", scope(exit_range))["report"]["report"]
    assert report["status"] == "UNSUPPORTED" and not report.get("syscall_checks"), report["status"]

    workspace = client.call("open_workspace", {"snapshot_id": syscall_snapshot})
    valid = rebind("v6.12-recorded-domain", "abi_result_range(-4095, 2147479552)")
    committed = client.call("commit_workspace", scope(valid))
    packed_rules = json.loads((Path(committed["package_path"]) / "contract_rules.json").read_text())
    assert sum(row["kind"] == "syscall_boundary" for row in packed_rules) == 358
    repinned = client.call("apply_change_set", apply_request(hello["workspace_id"], 0, "domain-pin", [
        {"op": "pin_dependency", "name": "syscalls", "version": committed["version"],
         "expected_version": hello["manifest"]["dependencies"]["syscalls"]},
    ]))
    report = client.call("verify_workspace", scope(repinned))["report"]["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED", report
    check, = report["syscall_checks"]
    assert (check["kind"], check["status"]) == ("call_refinement", "PROVED_UNDER_ASSUMPTION")
    assert check["caller_impl_hash"] == main["implHash"] and check["implementation_hash"] == write
    assert check["contract_hash"] == valid["identities"]["domain"]
    assert check["syscall_contract_hash"] == boundary["syscall_contract_hash"]


def check_clone_x86_64_abi(client, executable, directory, syscall_snapshot):
    baseline_path = PACKAGES / "syscalls"
    before = read_package(baseline_path)
    baseline = {
        "snapshot_id": syscall_snapshot,
        "version": json.loads(before["package.json"])["selection"]["version"],
        "package_path": str(baseline_path),
    }
    revised = publish_clone_x86_64(client.call, baseline)
    assert revised["version"] == CLONE_X86_64_VERSION
    before_bindings = selected_exports(before)
    after_bindings = selected_exports(read_package(Path(revised["package_path"])))
    assert before_bindings.keys() == after_bindings.keys()
    assert {name for name in before_bindings if before_bindings[name] != after_bindings[name]} == {"syscalls.clone"}
    assert read_package(baseline_path) == before

    consumers = []
    for label, dependency, invoke, child_check in (
        ("historical", baseline,
         "syscalls::clone(17u64, 0u64, &mut parent_tid, 0u64, &mut child_tid)",
         "child_tid == -1i32"),
        ("x86_64", revised,
         "syscalls::clone(0x01000011u64, 0u64, &mut parent_tid, &mut child_tid, 0u64)",
         "child_tid == syscalls::gettid() as I32"),
    ):
        # SIGCHLD with no shared VM, unchanged stack and unchanged TLS. The
        # corrected call also requests CLONE_CHILD_SETTID into the child's
        # private address space, which observes the fourth raw ABI word.
        consumer = publish_package(client.call, f"private_clone_{label}", {"syscalls": dependency},
            export("main", "() -> ExitStatus", f"""{{
                let mut parent_tid = -1i32;
                let mut child_tid = -1i32;
                unsafe {{
                    let child = {invoke} as I64;
                    if child == 0i64 {{ return if {child_check} {{ 0 }} else {{ 10 }}; }}
                    if child < 0i64 {{ return 1; }}
                    let mut status = -1i32;
                    loop {{
                        let joined = syscalls::wait4(child as I32, &mut status, 0i32, null) as I64;
                        if joined == -4i64 {{ continue; }}
                        if joined != child || status != 0i32 {{ return 2; }}
                        if child_tid != -1i32 || parent_tid != -1i32 {{ return 3; }}
                        return 0;
                    }}
                }}
            }}"""))
        consumers.append((label, consumer))
    with server(executable, Path(directory) / "clone-abi-fresh") as fresh:
        fresh.call("import_package", {"path": str(PACKAGES / "builtin")})
        for package in (baseline, revised, *(consumer for _, consumer in consumers)):
            loaded = fresh.call("import_package", {"path": package["package_path"]})
            assert loaded["snapshot_id"] == package["snapshot_id"]
        for label, consumer in consumers:
            for optimize in (False, True):
                artifact = fresh.call("build_package", {
                    "snapshot_id": consumer["snapshot_id"], "target": "linux-x86_64",
                    "optimize": optimize,
                })
                level = "O3" if optimize else "O0"
                with run_timing.step("command", f"inspect-clone-abi-{label}-{level}"):
                    check_executable(Path(artifact["artifact"]), Path(artifact["debug_artifact"]), freestanding=True)
                with run_timing.step("command", f"run-clone-abi-{label}-{level}"):
                    subprocess.run([artifact["artifact"]], check=True, timeout=10)
    run_timing.scenario(check_independent_worker, revised, directory)


def check_independent_worker(revised_syscalls, directory):
    # Reuse the runtime startup as compiled source. The dedicated clone
    # continuation needs assembly because the child returns on a new stack.
    files = read_package(Path(revised_syscalls["package_path"]))
    assert json.loads(files["package.json"])["selection"]["version"] == CLONE_X86_64_VERSION
    bindings = selected_exports(files)
    function_rows = {row["implHash"]: row for row in json.loads(files["functions.json"])}
    functions = {implementation: row["canonicalBody"] for implementation, row in function_rows.items()}
    numbers = {}
    for name in (
        "mmap", "mprotect", "munmap", "futex", "getpid", "gettid", "clone", "exit",
        "prctl", "seccomp", "mincore",
    ):
        body = functions[bindings[f"syscalls.{name}"]]
        numbers[name] = int(re.search(r"builtin::syscall[(]([0-9]+)", body)[1])
    assert "child_tidptr, tls" in functions[bindings["syscalls.clone"]]

    # Match the exact published wrappers to the already approved syscall
    # records. These records describe the kernel result; the private runtime
    # boundary is what retains ownership and initializes the control page.
    rules = json.loads(files["contract_rules.json"])
    for name, meaning, effect in (
        ("mmap", "mapped_address", "map_memory"),
        ("mprotect", "status", "change_memory_protection"),
        ("munmap", "status", "unmap_memory"),
    ):
        implementation = bindings[f"syscalls.{name}"]
        wrapper = function_rows[implementation]
        assert (wrapper["arch"], wrapper["os"]) == ("x86_64", "linux")
        boundary, = (rule["predicate"]["syscallBoundary"] for rule in rules
                     if rule["kind"] == "syscall_boundary"
                     and rule["predicate"]["syscallBoundary"]["implementationHash"] == implementation)
        recorded = boundary["entry"]["recorded"]
        assert recorded["syscall"] == name and recorded["number"] == numbers[name]
        assert recorded["providedContractHash"] == wrapper["providedContractHash"]
        assert recorded["effects"] == [effect] and recorded["outcome"]["meaning"] == meaning

    runtime = DRAFT / "src/server"
    fixture = Path(__file__).with_name("fixtures") / "independent_worker.rs"
    source = Path(directory, "independent-worker.rs")
    source.write_text("".join([
        "#![no_std]\n#![no_main]\n",
        *((runtime / name).read_text() for name in (
            "native_runtime.rs", "native_errno_start.rs", "native_start.rs",
            "worker_mapping_layout.rs", "native_thread_start.rs",
        )),
        *(f"const SYS_{name.upper()}: usize = {number};\n" for name, number in numbers.items()),
        "const _: () = assert!(SYS_CLONE == LLMLANG_NATIVE_CLONE);\n",
        "const _: () = assert!(SYS_EXIT == LLMLANG_NATIVE_THREAD_EXIT);\n",
        *(f"const _: () = assert!(SYS_{name} == independent_worker::{name});\n"
          for name in ("MMAP", "MPROTECT", "MUNMAP")),
        fixture.read_text(),
    ]), encoding="utf-8")
    for level in (0, 3):
        artifact = Path(directory, f"independent-worker-O{level}")
        with run_timing.step("compiler", f"independent-worker-O{level}"):
            subprocess.run([
                os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--crate-name", "independent_worker",
                "--target", "x86_64-unknown-linux-gnu", "-C", f"opt-level={level}", "-C", "panic=abort",
                "-C", "relocation-model=static", "-C", "link-arg=-nostartfiles",
                "-C", "link-arg=-static", "-o", artifact, source,
            ], check=True, timeout=30)
        with run_timing.step("command", f"inspect-independent-worker-O{level}"):
            headers = subprocess.check_output(["readelf", "-lW", artifact], text=True)
            assert "INTERP" not in headers and "DYNAMIC" not in headers, headers
            symbols = subprocess.check_output(["readelf", "-sW", artifact], text=True)
            assert re.search(r"\b_start$", symbols, re.M) and "lang_start_internal" not in symbols
            assert "__llmlang_start_independent_worker" in symbols
        with run_timing.step("command", f"run-independent-worker-O{level}"):
            subprocess.run([artifact], check=True, timeout=10)

    for name, operation, code, requirement in (
        ("unowned-storage", "let _ = independent_worker::Prepared::new(0usize);", "E0277", "Storage"),
        ("unpinned-entry", """struct Unpinned;
            fn start<S: independent_worker::Storage>(owner: independent_worker::Prepared<S>) {
                let _ = owner.start::<Unpinned>();
            }""", "E0277", "PinnedEntry"),
        ("fabricated-mapping", """let _ = independent_worker::Mapping::<()> {
            base: core::ptr::NonNull::dangling(), argument_type: core::marker::PhantomData,
        };""", "E0451", "private"),
        ("borrow-after-transfer", """fn start<S, E>(owner: independent_worker::Prepared<S>)
            where S: independent_worker::Storage, E: independent_worker::PinnedEntry<Storage = S> {
                let borrowed = owner.storage();
                let _ = owner.start::<E>();
                core::hint::black_box(borrowed);
            }""", "E0505", "owner"),
    ):
        invalid = Path(directory, f"independent-worker-{name}.rs")
        invalid.write_text(source.read_text(encoding="utf-8")
                           + f"\nfn reject_boundary() {{ {operation} }}\n", encoding="utf-8")
        with run_timing.step("compiler", f"refuse-independent-worker-{name}"):
            result = subprocess.run([
                os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--crate-name", "independent_worker_refusal",
                "--target", "x86_64-unknown-linux-gnu", "-C", "panic=abort", "--emit=metadata",
                "-o", Path(directory, f"independent-worker-{name}.rmeta"), invalid,
            ], capture_output=True, text=True, timeout=30)
        assert result.returncode != 0 and code in result.stderr and requirement in result.stderr, result.stderr


def check_stdlib_seek_edit(client, directory, stdlib):
    body = r"""{
        let options = record::stdlib::OpenOptions {
            access: constant::stdlib::FileAccess::ReadWrite,
            creation: constant::stdlib::FileCreation::OpenExisting,
            truncate: false, append: false,
        };
        let mut file = match stdlib::io::open(b"seek-edit", options) {
            Ok(file) => file,
            Err(_) => return 1,
        };
        match stdlib::io::seek(&mut file, constant::stdlib::SeekFrom::End(3i64)) {
            Ok(5u64) => (),
            _ => return 2,
        }
        let mut buffer = [165u8; 5];
        match stdlib::io::read(&mut file, &mut buffer) {
            Ok(constant::stdlib::ReadOutcome::Eof) => (),
            _ => return 3,
        }
        if buffer[0usize] != 165u8 || buffer[1usize] != 165u8 || buffer[2usize] != 165u8
            || buffer[3usize] != 165u8 || buffer[4usize] != 165u8 { return 4; }
        match stdlib::io::seek(&mut file, constant::stdlib::SeekFrom::Current(0i64)) {
            Ok(5u64) => (),
            _ => return 5,
        }
        match stdlib::io::seek(&mut file, constant::stdlib::SeekFrom::End(0i64)) {
            Ok(2u64) => (),
            _ => return 6,
        }
        match stdlib::io::seek(&mut file, constant::stdlib::SeekFrom::Start(5u64)) {
            Ok(5u64) => (),
            _ => return 7,
        }
        match stdlib::io::write(&mut file, b"\xff") {
            Ok(1u64) => (),
            _ => return 8,
        }
        match stdlib::io::seek(&mut file, constant::stdlib::SeekFrom::End(-4i64)) {
            Ok(2u64) => (),
            _ => return 9,
        }
        match stdlib::io::read(&mut file, &mut buffer) {
            Ok(constant::stdlib::ReadOutcome::Bytes(4u64)) => (),
            _ => return 10,
        }
        if buffer[0usize] != 0u8 || buffer[1usize] != 0u8 || buffer[2usize] != 0u8
            || buffer[3usize] != 255u8 || buffer[4usize] != 165u8 { return 11; }
        match stdlib::io::seek(&mut file, constant::stdlib::SeekFrom::Current(0i64)) {
            Ok(6u64) => 0,
            _ => 12,
        }
    }"""
    program = publish_package(client.call, "stdlib_seek_edit", {"stdlib": stdlib}, [
        *export("main", "() -> ExitStatus", body),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ])
    for optimize in (False, True):
        built = client.call("build_package", {
            "snapshot_id": program["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
        })
        level = "O3" if optimize else "O0"
        work = Path(directory, f"stdlib-seek-edit-{level}")
        work.mkdir()
        destination = work / "seek-edit"
        destination.write_bytes(b"AB")
        subprocess.run([built["artifact"]], cwd=work, check=True, timeout=10)
        assert destination.read_bytes() == b"AB\x00\x00\x00\xff", level


def check_syscall_words(artifact, exports, directory):
    source = Path(directory, "syscall-words.rs")
    source.write_text(f"""
use llmlang_native::{{{exports['syscalls.read']} as read, {exports['syscalls.write']} as write}};
use llmlang_native::{{{exports['syscalls.getpid']} as getpid,
    {exports['syscalls.gettid']} as gettid, {exports['syscalls.getpriority']} as getpriority}};
use std::{{fs::File, os::fd::AsRawFd}};

fn main() {{
    let paths: Vec<_> = std::env::args_os().skip(1).collect();
    let input = File::open(&paths[0]).unwrap();
    let output = File::create(&paths[1]).unwrap();
    let mut bytes = [0u8; 8];
    let ptr = bytes.as_mut_ptr() as usize;
    let bad_fd = u32::MAX as usize;
    unsafe {{
        assert_eq!(getpid(), std::process::id() as isize);
        assert_eq!(gettid(), getpid());
        assert!((1..=40).contains(&getpriority(0, 0)));
        assert_eq!(read(bad_fd, ptr, bytes.len()), -9);
        assert_eq!(read(input.as_raw_fd() as usize, ptr, bytes.len()), 3);
        assert_eq!(read(input.as_raw_fd() as usize, ptr, bytes.len()), 0);
        assert_eq!(write(bad_fd, ptr, 3), -9);
        assert_eq!(write(output.as_raw_fd() as usize, ptr, 3), 3);
    }}
}}
""", encoding="utf-8")
    program = Path(directory, "syscall-words")
    subprocess.run(
        [os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--crate-name", "syscall_words",
         "--extern", f"llmlang_native={artifact}", "-o", program, source],
        check=True, timeout=30,
    )
    input_file, output_file = (Path(directory, name) for name in ("raw-input", "raw-output"))
    input_file.write_bytes(b"abc")
    assert execute(program, input_file, output_file) == (0, b"")
    assert output_file.read_bytes() == b"abc"


READ_EXACT_PROGRESS = """{
    let options = record::stdlib::OpenOptions {
        access: constant::stdlib::FileAccess::ReadOnly,
        creation: constant::stdlib::FileCreation::OpenExisting,
        truncate: false, append: false,
    };
    let mut file = match stdlib::io::open(b"short-read", options) {
        Ok(file) => file,
        Err(_) => return 1,
    };
    let mut buffer = [165u8; 6];
    match stdlib::io::read_exact(&mut file, &mut buffer[1usize..5usize]) {
        Err(progress) => {
            match progress.cause {
                constant::stdlib::IoError::UnexpectedEof => (),
                _ => return 2,
            }
            if progress.transferred != 2u64 { return 3; }
        }
        Ok(()) => return 4,
    }
    match stdlib::io::read(&mut file, &mut buffer[1usize..1usize]) {
        Ok(constant::stdlib::ReadOutcome::EmptyRequest) => (),
        _ => return 5,
    }
    match stdlib::io::read(&mut file, &mut buffer[3usize..5usize]) {
        Ok(constant::stdlib::ReadOutcome::Eof) => (),
        _ => return 6,
    }
    if buffer[0usize] != 165u8 || buffer[1usize] != 0u8 || buffer[2usize] != 255u8
        || buffer[3usize] != 165u8 || buffer[4usize] != 165u8 || buffer[5usize] != 165u8 {
        return 7;
    }
    0
}"""


def check_stdlib_io_consumers(client, work, stdlib_version, edition, *, scoped_types):
    (work / os.fsdecode(b"data-\xff")).write_bytes(b"x")

    # Exercise calls authored in LLMLang through the ordinary build path.
    body = """{
    let options = OpenOptions { access: FileAccess::ReadOnly, creation: FileCreation::OpenExisting,
                                truncate: false, append: false };
    let mut file = match stdlib::io::open(b"data-\\xff", options) {
        Ok(file) => file,
        Err(_) => return 1,
    };
    let mut buf = [0u8; 1];
    match stdlib::io::read(&mut file, &mut buf) {
        Ok(ReadOutcome::Bytes(1)) => (),
        _ => return 2,
    }
    match stdlib::io::close(file) {
        CLOSE_ARMS
    }
}"""
    cases = [
        ("Ok(()) => 0, Err(_) => 3,", True),
        ("Ok(()) => { stdlib::io::close(file); 0 }, Err(_) => 3,", False),
        ("Ok(()) => 0, Err(_) => { stdlib::io::close(file); 3 },", False),
    ]
    name = "io-check-source" if edition == "2.5.8.1.1" else "io-check"
    if scoped_types:
        name = "io-check-source-enums"
        for kind in ("FileAccess", "FileCreation", "ReadOutcome"):
            body = body.replace(f"{kind}::", f"constant::stdlib::{kind}::")
        body = body.replace("OpenOptions {", "record::stdlib::OpenOptions {")
    consumers = [(body.replace("CLOSE_ARMS", arms), succeeds, (False,)) for arms, succeeds in cases]
    if scoped_types:
        (work / "short-read").write_bytes(b"\x00\xff")
        consumers.append((READ_EXACT_PROGRESS, True, (False, True)))
    for version, (source, succeeds, optimizations) in enumerate(consumers, 1):
        workspace = client.call("create_package", {"name": name, "language_version": edition})
        operations = [
            {"op": "set_version", "version": str(version), "expected_version": None},
            {"op": "pin_dependency", "name": "stdlib", "version": stdlib_version,
             "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
             "canonical_body": source, "provided_contract": local("plain")},
            {"op": "put_interface", "id": "api", "name": "main", "public_contract": local("plain")},
            {"op": "bind", "interface": local("api"), "implementation": local("main"),
             "expected_implementation": None},
            {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
        ]
        applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "io", operations))
        committed = client.call("commit_workspace", scope(applied))
        for optimize in optimizations:
            built = client.call("build_package", {
                "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            }, succeeds=succeeds)
            if succeeds:
                subprocess.run([built["artifact"]], cwd=work, check=True, timeout=10)
            else:
                assert "use of moved value" in json.dumps(built), built


def check_linux_io_constants(client):
    package = PACKAGES / "syscalls"
    imported = client.call("import_package", {"path": str(package)})
    selected_version = json.loads((package / "package.json").read_text())["selection"]["version"]
    assert imported["version"] == selected_version, imported
    expected_literals = {
        "LINUX_AT_FDCWD": {"type": "I32", "signedValue": "-100"},
        "LINUX_O_CLOEXEC": {"type": "I32", "signedValue": str(0o2000000)},
        "LINUX_O_NONBLOCK": {"type": "I32", "signedValue": str(0o4000)},
        "LINUX_O_NOCTTY": {"type": "I32", "signedValue": str(0o400)},
        "LINUX_CREATION_MODE": {"type": "U16", "unsignedValue": str(0o666)},
    }
    syscall_rows = json.loads((package / "constants.json").read_text())
    assert {row["name"]: row["canonicalDeclaration"] for row in syscall_rows} == {
        f"syscalls.{name}": {"literal": declaration}
        for name, declaration in expected_literals.items()
    }
    return imported["version"], syscall_rows


def check_source_stdlib_io(client, directory, capture, package=PACKAGES / "stdlib"):
    package_enums = bool(json.loads((package / "constants.json").read_text()))
    syscalls_pin, syscall_constants = check_linux_io_constants(client) if package_enums else (None, ())
    snapshot = client.call("import_package", {"path": str(package)})
    built = client.call("build_package", {
        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
    })
    names = ("open", "stdin", "stdout", "stderr", "read", "write", "seek", "close", "read_exact", "write_all")
    assert set(built["exports"]) == STDLIB_SOURCE_EXPORTS | {"stdlib.io." + name for name in names}
    exports = {name: built["exports"]["stdlib.io." + name] for name in names}
    source = capture.read_text()
    assert "mod llmlang_io" not in source
    assert ("pub enum IoError" not in source) == package_enums
    for row in syscall_constants:
        assert f"pub const Constant_{row['constantHash']}" in source, row["name"]
    for syscall in ("openat", "fstat", "stat", "fcntl", "read", "write", "lseek", "close"):
        assert f"llmlang_syscall_{syscall}__" in source, syscall

    structures = json.loads((package / "structures.json").read_text())
    file_impl, = (row["structImplHash"] for row in json.loads((package / "structure_bindings.json").read_text())
                  if row["name"] == "stdlib.File" and (row["arch"], row["os"]) == ("x86_64", "linux"))
    aliases = {
        row["canonicalDeclaration"]["name"].removeprefix("stdlib."): f"Record_{row['structImplHash']}"
        for row in structures
        if row["canonicalDeclaration"]["name"] != "stdlib.File" or row["structImplHash"] == file_impl
    }
    constants = package / "constants.json"
    if package_enums:
        enum_names = {"FileAccess", "FileCreation", "IoError", "ReadOutcome", "SeekFrom"}
        assert set(aliases) == {"File", "OpenOptions", "TransferError", "DecimalDigits"}
        manifest = json.loads((package / "manifest.json").read_text())
        assert manifest["profile"] == "llmlang.spg.tables.v15", manifest
        assert manifest["dependencies"]["syscalls"] == syscalls_pin, manifest
        assert "linux.syscalls" not in manifest["dependencies"], manifest
        assert "linux.syscalls.constants" not in manifest["dependencies"], manifest
        constant_rows = json.loads(constants.read_text())
        assert {row["name"] for row in constant_rows} == {f"stdlib.{name}" for name in enum_names}
        assert all("enumeration" in row["canonicalDeclaration"] for row in constant_rows), constant_rows
        enum_aliases = {
            row["name"].removeprefix("stdlib."): f"Constant_{row['constantHash']}"
            for row in constant_rows
        }
        aliases.update(enum_aliases)
    expected_aliases = {"File", "DecimalDigits"}
    if package_enums:
        expected_aliases.update(("FileAccess", "FileCreation", "IoError", "OpenOptions",
                                 "ReadOutcome", "SeekFrom", "TransferError"))
    assert set(aliases) == expected_aliases
    work = Path(directory, f"source-stdlib-io-{snapshot['version']}")
    work.mkdir()
    run_timing.scenario(check_stdlib_source, Path(built["artifact"]), built["exports"], work)
    os.mkfifo(work / "fifo")
    harness = work / "stdlib_io.rs"
    imports = []
    for name, symbol in exports.items():
        if name in {"stdin", "stdout", "stderr"}:
            imports.append("#[cfg(llmlang_uninstrumented_syscalls)]")
        imports.append(f"use llmlang_native::{symbol} as {name};")
    imports.extend(f"use llmlang_native::{item} as {name};" for name, item in aliases.items())
    fixture = Path(__file__).with_name("fixtures") / "stdlib_io.rs"
    harness.write_text("\n".join(imports) + "\n" + fixture.read_text())
    executable = work / "stdlib_io"
    rustc = os.environ["LLMLANG_REAL_RUSTC"]
    compile_harness = [rustc, "--edition=2021", "--cfg", "llmlang_raw_syscalls"]
    if package_enums:
        compile_harness.extend(("--cfg", "llmlang_package_enums"))
    subprocess.run([*compile_harness, "--cfg", "llmlang_uninstrumented_syscalls",
                    "--extern", f"llmlang_native={built['artifact']}", harness,
                    "-o", executable], check=True, timeout=40)
    subprocess.run([executable], cwd=work, umask=0o027, preexec_fn=limit_file_size, check=True, timeout=10)

    run_timing.scenario(check_stdio_fixture, executable)

    optimized = client.call("build_package", {
        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64", "optimize": True,
    })
    assert optimized["exports"] == built["exports"]
    optimized_work = work / "optimized"
    optimized_work.mkdir()
    os.mkfifo(optimized_work / "fifo")
    executable = optimized_work / "stdlib_io"
    subprocess.run([*compile_harness, "--cfg", "llmlang_uninstrumented_syscalls",
                    "-C", "opt-level=3", "--extern", f"llmlang_native={optimized['artifact']}",
                    harness, "-o", executable], check=True, timeout=40)
    subprocess.run([executable], cwd=optimized_work, umask=0o027, preexec_fn=limit_file_size,
                   check=True, timeout=10)

    run_timing.scenario(check_stdio_fixture, executable)

    if package_enums:
        run_timing.scenario(check_mediated_sync_read, built["artifact"], exports, aliases, work, 0)
        run_timing.scenario(check_mediated_sync_read, optimized["artifact"], exports, aliases, optimized_work, 3)

    # Recompile the same generated source with only the raw syscall boundary
    # replaced to exercise deterministic kernel outcomes.
    faults = work / "faults.o"
    subprocess.run(["cc", "-DLLMLANG_RAW_SYSCALL_TEST", "-c", "-Wall", "-Wextra", "-Werror",
                    fixture.with_name("stdlib_io_faults.c"), "-o", faults], check=True, timeout=30)
    shim = """unsafe fn raw_syscall(number: usize, args: [usize; 6]) -> isize {
        extern "C" { fn script_raw_syscall(number: usize, args: *const usize) -> isize; }
        unsafe { script_raw_syscall(number, args.as_ptr()) }
    }"""
    anchor = "unsafe fn raw_syscall(number: usize, args: [usize; 6]) -> isize {"
    assert source.count(anchor) == 1
    instrumented = work / "instrumented.rs"
    instrumented.write_text(source.replace(anchor, anchor.replace("raw_syscall", "raw_syscall_host"))
                            + "\n" + shim)
    library = work / "libllmlang_native_instrumented.rlib"
    subprocess.run([rustc, "--edition=2021", "--crate-name", "llmlang_native", "--crate-type", "rlib",
                    "-A", "warnings", "-o", library, instrumented], check=True, timeout=40)
    executable = work / "stdlib_io_instrumented"
    subprocess.run([*compile_harness, "--extern", f"llmlang_native={library}", harness,
                    "-C", f"link-arg={faults}", "-C", "link-arg=-Wl,--wrap=read,--wrap=write,--wrap=close",
                    "-o", executable], check=True, timeout=40)
    fault_work = work / "scripted"
    fault_work.mkdir()
    os.mkfifo(fault_work / "fifo")
    subprocess.run([executable], cwd=fault_work, umask=0o027, preexec_fn=limit_file_size,
                   check=True, timeout=10)
    check_stdlib_io_consumers(client, work, snapshot["version"], "2.5.8.1.1", scoped_types=package_enums)
    from resource_ownership_target import check_resource_ownership
    syscalls_version = json.loads((package / "manifest.json").read_text())["dependencies"]["syscalls"]
    check_resource_ownership(client, snapshot["version"], syscalls_version, package_enums)
    if package_enums:
        check_enum_rejections(client, snapshot["version"])


def check_enum_rejections(client, stdlib_version):
    for name, body, stage, diagnostic in [
        ("enum_arity", "{ let v = constant::stdlib::ReadOutcome::Bytes(); 0 }",
         "apply", "wrong enum constructor arity"),
        ("enum_match", """{
            match constant::stdlib::ReadOutcome::Eof {
                constant::stdlib::ReadOutcome::Eof => 0,
            }
        }""", "build", "non-exhaustive patterns"),
    ]:
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        operations = [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "pin_dependency", "name": "stdlib", "version": stdlib_version, "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
             "canonical_body": body, "provided_contract": local("plain")},
            {"op": "put_interface", "id": "api", "name": "main", "public_contract": local("plain")},
            {"op": "bind", "interface": local("api"), "implementation": local("main"),
             "expected_implementation": None},
        ]
        result = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, name, operations), succeeds=stage != "apply")
        if stage == "build":
            snapshot = client.call("commit_workspace", scope(result))
            result = client.call("build_package", {
                "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
            }, succeeds=False)
        assert diagnostic in result["message"], result


def check_simd(client, directory, capture, qemu=None):
    workspace = client.call("create_package", {"name": "simdcheck", "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "put_contract", "id": "plain", "rules": []}]
    for name in ("builtin", "libm"):
        dependency = client.call("import_package", {"path": str(PACKAGES / name)})
        operations.append({"op": "pin_dependency", "name": name, "version": dependency["version"],
                           "expected_version": None})
    cases = [
        ("sat", "(a: ReadBlock<U8,16>, b: ReadBlock<U8,16>, out: WriteBlock<U8,16>) -> Unit", """{
    let x: Vector<U8,16> = libm::simd_load_u8x16(a);
    let y: Vector<U8,16> = libm::simd_load_u8x16(b);
    libm::simd_store_u8x16(out, libm::simd_add_sat_u8x16(x, y))
}"""),
        ("reverse", "(source: ReadBlock<I32,4>, out: WriteBlock<I32,4>) -> Unit", """{
    let value = libm::simd_load_i32x4(source);
    let reversed = libm::simd_shuffle_i32x4(value, 0x1bu8);
    libm::simd_store_i32x4(out, reversed)
}"""),
        ("shuffle_words", "(source: ReadBlock<I32,4>, control: U8, out: WriteBlock<I32,4>) -> Unit", """
{
    let value = libm::simd_load_i32x4(source);
    libm::simd_store_i32x4(out, libm::simd_shuffle_i32x4(value, control))
}"""),
        ("shuffle_pair", "(a: ReadBlock<I32,4>, b: ReadBlock<I32,4>, control: U8, out: WriteBlock<I32,4>) -> Unit", """
{
    let left = libm::simd_load_i32x4(a);
    let right = libm::simd_load_i32x4(b);
    libm::simd_store_i32x4(out, libm::simd_shufps_bits_i32x4(left, right, control))
}"""),
        ("has_sse3", "() -> Bool", '{ cpu_supports("sse3") }'),
        ("crc", "(acc: U32, word: U32) -> U32", "{ libm::simd_crc32c_u32(acc, word) }"),
        ("extract", "(word: U64, index: U8, length: U8) -> U64",
         "{ libm::simd_extrq_u64(word, index, length) }"),
        ("has_ssse3", "() -> Bool", '{ cpu_supports("ssse3") }'),
        ("has_sse41", "() -> Bool", '{ cpu_supports("sse4.1") }'),
        ("has_sse42", "() -> Bool", '{ cpu_supports("sse4.2") }'),
        ("has_sse4a", "() -> Bool", '{ cpu_supports("sse4a") }'),
        ("has_sse2", "() -> Bool", '{ cpu_supports("sse2") }'),
        ("extract_raw", "(word: U64, control: U64) -> U64",
         '{ asm_xmm_u64("extrq {dst}, {src}", word, control) }'),
        ("xor", "(a: U64, b: U64) -> U64",
         '{ asm_xmm_u64("pxor {dst}, {src}", a, b) }'),
    ]
    for kind, lanes, suffix in (("U8", 16, "u8x16"), ("I16", 8, "i16x8"), ("I32", 4, "i32x4")):
        signature = f"(value: {kind}, out: WriteBlock<{kind},{lanes}>) -> Unit"
        body = f"{{ libm::simd_store_{suffix}(out, libm::simd_splat_{suffix}(value)) }}"
        cases.append((f"splat_{suffix}", signature, body))
    for name, operation, kind, lanes, suffix in (
        ("wrap8", "add_wrap", "U8", 16, "u8x16"),
        ("wrap16", "add_wrap", "I16", 8, "i16x8"),
        ("wrap32", "add_wrap", "I32", 4, "i32x4"),
        ("sat16", "add_sat", "I16", 8, "i16x8"),
        ("multiply", "mul_wrap", "I32", 4, "i32x4"),
        ("shuffle_bytes", "pshufb", "U8", 16, "u8x16"),
        ("horizontal_add", "haddpd_bits", "I32", 4, "i32x4"),
    ):
        signature = f"(a: ReadBlock<{kind},{lanes}>, b: ReadBlock<{kind},{lanes}>, out: WriteBlock<{kind},{lanes}>) -> Unit"
        body = f"""{{
    let x = libm::simd_load_{suffix}(a);
    let y = libm::simd_load_{suffix}(b);
    libm::simd_store_{suffix}(out, libm::simd_{operation}_{suffix}(x, y))
}}"""
        cases.append((name, signature, body))
    for name, signature, body in cases:
        operations.extend([
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
             "provided_contract": local("plain")},
            {"op": "put_interface", "id": f"{name}_api", "name": f"simdcheck.{name}",
             "public_contract": local("plain")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
        ])
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "simd", operations))
    ids = applied["identities"]
    for case, signature, source in [
        ("raw", "(value: U8) -> Vector<U8,16>", "{ builtin__simd_splat_u8x16(value) }"),
        ("unsupported", "(value: Vector<I16,16>) -> Unit", "{ () }"),
        ("asm-memory", "() -> U64", '{ asm_xmm_u64("movq {dst}, [{src}]", 0u64, 0u64) }'),
        ("asm-vector-memory", "(value: Vector<U8,16>) -> Vector<U8,16>",
         '{ asm_xmm_v128("paddb {dst}, [{src}]", value, value) }'),
        ("cpu-unknown", "() -> Bool", '{ cpu_supports("sse4aa") }'),
        ("cpu-dynamic", "() -> Bool", '{ let name = "sse4a"; cpu_supports(name) }'),
        ("asm-template", "() -> U64", '{ let template = "pxor {dst}, {src}"; asm_xmm_u64(template, 0u64, 0u64) }'),
    ]:
        rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], 1, case, [
            {"op": "put_function", "id": case, "signature": signature, "canonical_body": source,
             "provided_contract": ids["plain"]},
        ]), succeeds=False)
        expected = "ValidationFailed" if case == "raw" else "InvalidArguments"
        assert rejected["code"] == expected, rejected
    report = client.call("verify_workspace", scope(applied))["report"]["report"]
    primitives = {row["primitive"]: row for row in report["primitive_boundaries"]}
    assert not any(name.startswith("builtin__simd_") for name in primitives)
    assert primitives["register_asm"]["status"] == "ASSUMED"
    assert primitives["cpu_supports"]["status"] == "ASSUMED"
    committed = client.call("commit_workspace", scope(applied))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    rustc = os.environ["LLMLANG_REAL_RUSTC"]
    optimized = Path(directory, "libsimd_optimized.rlib")
    subprocess.run([rustc, "--edition=2021", "--crate-type", "rlib", "--crate-name", "llmlang_native",
                    "-C", "opt-level=3", capture, "-o", optimized], check=True, timeout=40)
    harness = Path(directory, "simd-interface.rs")
    imports = [f"use llmlang_native::{symbol} as {name.split('.')[-1]};"
               for name, symbol in built["exports"].items()]
    harness.write_text("\n".join(imports) + """
#[no_mangle]
#[inline(never)]
pub fn simd_check_sat(a: &[u8; 16], b: &[u8; 16], out: &mut [u8; 16]) {
    sat(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_wrap8(a: &[u8; 16], b: &[u8; 16], out: &mut [u8; 16]) {
    wrap8(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_wrap16(a: &[i16; 8], b: &[i16; 8], out: &mut [i16; 8]) {
    wrap16(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_wrap32(a: &[i32; 4], b: &[i32; 4], out: &mut [i32; 4]) {
    wrap32(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_sat16(a: &[i16; 8], b: &[i16; 8], out: &mut [i16; 8]) {
    sat16(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_reverse(input: &[i32; 4], out: &mut [i32; 4]) {
    reverse(input, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_extrq(word: u64, index: u8, length: u8) -> u64 {
    extract(word, index, length)
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_extrq_raw(word: u64, control: u64) -> u64 {
    extract_raw(word, control)
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_crc(acc: u32, word: u32) -> u32 {
    crc(acc, word)
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_multiply(a: &[i32; 4], b: &[i32; 4], out: &mut [i32; 4]) {
    multiply(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_shuffle_bytes(a: &[u8; 16], b: &[u8; 16], out: &mut [u8; 16]) {
    shuffle_bytes(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_horizontal_add(a: &[i32; 4], b: &[i32; 4], out: &mut [i32; 4]) {
    horizontal_add(a, b, out);
}
fn guard_pages() {
    use core::ffi::c_void;
    extern "C" {
        fn getpagesize() -> i32;
        fn mmap(addr: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, offset: isize) -> *mut c_void;
        fn mprotect(addr: *mut c_void, len: usize, prot: i32) -> i32;
        fn munmap(addr: *mut c_void, len: usize) -> i32;
    }
    unsafe {
        let size = getpagesize() as usize;
        let page = mmap(core::ptr::null_mut(), size * 3, 0, 0x22, -1, 0).cast::<u8>();
        assert_ne!(page as usize, usize::MAX);
        let writable = page.add(size);
        assert_eq!(mprotect(writable.cast(), size, 3), 0);
        for start in [writable, writable.add(size - 16)] {
            let block = &mut *start.cast::<[u8; 16]>();
            splat_u8x16(250, block);
            let mut out = [0; 16];
            simd_check_sat(block, &[10; 16], &mut out);
            assert_eq!(out, [255; 16]);
            simd_check_sat(&[240; 16], &[3; 16], block);
            assert_eq!(*block, [243; 16]);

            let block = &mut *start.cast::<[i16; 8]>();
            splat_i16x8(i16::MAX, block);
            let mut out = [0; 8];
            simd_check_wrap16(block, &[1; 8], &mut out);
            simd_check_sat16(&out, &[-1; 8], block);
            assert_eq!(*block, [i16::MIN; 8]);

            let block = &mut *start.cast::<[i32; 4]>();
            splat_i32x4(i32::MAX, block);
            let mut out = [0; 4];
            simd_check_wrap32(block, &[1; 4], &mut out);
            simd_check_reverse(&out, block);
            assert_eq!(*block, [i32::MIN; 4]);
        }
        assert_eq!(munmap(page.cast(), size * 3), 0);
    }
}
fn main() {
    let mut bytes = [0u8; 16];
    simd_check_sat(std::hint::black_box(&[250; 16]), &[10; 16], &mut bytes);
    assert_eq!(bytes, [255; 16]);
    for x in 0..=u8::MAX {
        for y in 0..=u8::MAX {
            let a = std::array::from_fn(|i| x.wrapping_add(i as u8));
            let b = std::array::from_fn(|i| y.wrapping_sub(3 * i as u8));
            simd_check_sat(&a, &b, &mut bytes);
            assert_eq!(bytes, std::array::from_fn(|i| a[i].saturating_add(b[i])));
            simd_check_wrap8(&a, &b, &mut bytes);
            assert_eq!(bytes, std::array::from_fn(|i| a[i].wrapping_add(b[i])));
        }
    }
    for x in [i16::MIN, -32767, -1, 0, 1, 32766, i16::MAX] {
        for y in [i16::MIN, -32767, -1, 0, 1, 32766, i16::MAX] {
            let a = [x, y, x, y, x, y, x, y];
            let b = [y, x, y, x, y, x, y, x];
            let mut out = [0; 8];
            simd_check_wrap16(&a, &b, &mut out);
            assert_eq!(out, std::array::from_fn(|i| a[i].wrapping_add(b[i])));
            simd_check_sat16(&a, &b, &mut out);
            assert_eq!(out, std::array::from_fn(|i| a[i].saturating_add(b[i])));
        }
    }
    let a = [i32::MIN, i32::MAX, 0x33333333, -1];
    let b = [-1, 1, 3, 42];
    let mut out = [0; 4];
    simd_check_wrap32(&a, &b, &mut out);
    assert_eq!(out, std::array::from_fn(|i| a[i].wrapping_add(b[i])));
    let mut ints = [0i32; 4];
    simd_check_reverse(std::hint::black_box(&[3, 1, 4, 2]), &mut ints);
    assert_eq!(ints, [2, 4, 1, 3]);
    assert_eq!(simd_check_crc(0, 0x12345678), 0xfa745634);
    assert_eq!(!simd_check_crc(!0, u32::from_le_bytes(*b"1234")), 0xf63af4ee);
    let a = std::hint::black_box([i32::MIN, i32::MAX, 0x33333333, -1]);
    let b = [-1, i32::MAX, 7, 42];
    simd_check_multiply(&a, &b, &mut ints);
    assert_eq!(ints, std::array::from_fn(|i| a[i].wrapping_mul(b[i])));
    let source = std::hint::black_box(std::array::from_fn(|i| i as u8 + 10));
    for mask in 0..=u8::MAX {
        let control = std::array::from_fn(|i| mask.wrapping_add(i as u8 * 7));
        simd_check_shuffle_bytes(&source, &control, &mut bytes);
        assert_eq!(bytes, control.map(|byte| if byte >= 128 { 0 } else { source[(byte & 15) as usize] }));
    }
    guard_pages();
    let x = [i32::MIN, 29, i32::MAX, -7];
    let y = [20, 13, -32, i32::MIN];
    for control in 0..=u8::MAX {
        let lane = |i| ((control >> (2 * i)) & 3u8) as usize;
        shuffle_words(&x, control, &mut ints);
        assert_eq!(ints, std::array::from_fn(|i| x[lane(i)]));
        shuffle_pair(&x, &y, control, &mut ints);
        assert_eq!(ints, [x[lane(0)], x[lane(1)], y[lane(2)], y[lane(3)]]);
    }
    let transport = |words: [u64; 2]| -> [i32; 4] {
        std::array::from_fn(|i| (words[i / 2] >> ((i % 2) * 32)) as i32)
    };
    for (x, y, expected) in [
        ([1.0f64.to_bits(), 2.0f64.to_bits()], [3.0f64.to_bits(), 4.0f64.to_bits()],
         [3.0f64.to_bits(), 7.0f64.to_bits()]),
        ([(-0.0f64).to_bits(); 2], [1, 1], [(-0.0f64).to_bits(), 2]),
        ([f64::INFINITY.to_bits(), f64::NEG_INFINITY.to_bits()], [0xfff0_0000_0000_0001, 0],
         [0x7ff8_0000_0000_0000; 2]),
    ] {
        simd_check_horizontal_add(&transport(x), &transport(y), &mut ints);
        assert_eq!(ints, transport(expected));
    }
    let mut original = 0u32;
    let mut observed = 0u32;
    let host = 0xbfc1u32;
    unsafe {
        core::arch::asm!("stmxcsr [{}]", in(reg) &mut original);
        core::arch::asm!("ldmxcsr [{}]", in(reg) &host);
    }
    simd_check_horizontal_add(&transport([1, 1]), &transport([1, 1]), &mut ints);
    unsafe {
        core::arch::asm!("stmxcsr [{}]", in(reg) &mut observed);
        core::arch::asm!("ldmxcsr [{}]", in(reg) &original);
    }
    assert_eq!(observed, host);
    assert_eq!(ints, transport([2, 2]));
    let word = std::hint::black_box(0xf654_32ff_1200_ffea_u64);
    let sse4a = has_sse4a();
    assert_eq!(sse4a, std::is_x86_feature_detected!("sse4a"));
    assert!(has_sse2());
    if let Some(expected) = std::env::args().nth(1) {
        let enabled = expected == "enabled";
        assert_eq!(sse4a, expected != "baseline");
        assert_eq!([has_sse3(), has_ssse3(), has_sse41(), has_sse42()], [enabled; 4]);
    }
    for index in 0..=u8::MAX {
        for length in 0..=u8::MAX {
            let start = index % 64;
            let width = match length % 64 {
                0 => 64 - start,
                count => count.min(64 - start),
            };
            let expected = ((u128::from(word) >> start) % (1u128 << width)) as u64;
            assert_eq!(simd_check_extrq(word, index, length), expected, "{index}, {length}");
            let control = (u64::from(start) << 8) | u64::from(width & 63);
            if sse4a {
                assert_eq!(simd_check_extrq_raw(word, control), expected);
            }
        }
    }
    assert_eq!(xor(word, 0x1234), word ^ 0x1234);
}
""")
    for label, artifact, level in [("draft", built["artifact"], "0"), ("optimized", optimized, "3")]:
        program = Path(directory, f"simd-{label}")
        subprocess.run([rustc, "--edition=2021", "--extern", f"llmlang_native={artifact}",
                        "-C", f"opt-level={level}", harness, "-o", program], check=True, timeout=30)
        assert execute(program) == (0, b"")
        if qemu:
            for cpu, expected in (
                ("qemu64,-pni,-ssse3,-sse4.1,-sse4.2,-sse4a", "baseline"),
                ("qemu64,-pni,-ssse3,-sse4.1,-sse4.2,+sse4a", "sse4a"),
                ("qemu64,+pni,+ssse3,+sse4.1,+sse4.2,+sse4a", "enabled"),
            ):
                subprocess.run([qemu, "-cpu", cpu, program, expected], check=True, timeout=30)
        if level == "3":
            asm = subprocess.check_output(["objdump", "-d", program], text=True)
            sections = re.split(r"(?m)^\s*[0-9a-f]+ <([^>]+)>:\s*$", asm)
            for name, mnemonic in [
                ("sat", "paddusb"),
                ("wrap8", "paddb"),
                ("wrap16", "paddw"),
                ("wrap32", "paddd"),
                ("sat16", "paddsw"),
                ("reverse", "pshufd|shufps"),
            ]:
                kernel, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                           if symbol == f"simd_check_{name}")
                assert re.search(rf"\b(?:{mnemonic})\b", kernel), (name, kernel)
                assert re.search(r"\b(?:movdqu|movups|movupd)\b", kernel), kernel
                assert not re.search(r"\bcallq?\b", kernel), kernel

            kernel, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                       if symbol == "simd_check_extrq")
            assert "llmlang_source_" not in kernel, kernel
            assert re.search(r"\bextrq\s+%xmm", kernel), kernel
            raw, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                    if symbol == "simd_check_extrq_raw")
            assert re.search(r"\bextrq\s+%xmm", raw), raw
            assert not re.search(r"\b(?:j[a-z]+|callq?|cpuid)\b", raw), raw

            for name, mnemonic in [("crc", "crc32"), ("multiply", "pmulld"), ("shuffle_bytes", "pshufb")]:
                kernel, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                           if symbol == f"simd_check_{name}")
                assert re.search(rf"\b{mnemonic}\b", kernel), (name, kernel)

            kernel, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                       if symbol == "simd_check_horizontal_add")
            for mnemonic in ("haddpd", "addpd", "stmxcsr", "ldmxcsr"):
                assert re.search(rf"\b{mnemonic}\b", kernel), kernel


    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    after_lowering = client.call("verify_workspace", scope(workspace))["report"]["report"]
    assert after_lowering["primitive_boundaries"] == report["primitive_boundaries"]
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "simd-unmodeled-proof", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        {"op": "put_contract", "id": "prove", "rules": [{"kind": "ensures", "predicate": True}]},
        {"op": "put_function", "id": "unproved", "signature": "(value: U8) -> Vector<U8,16>",
         "canonical_body": "{ libm::simd_splat_u8x16(value) }", "provided_contract": local("prove")},
    ]))
    rejected = client.call("commit_workspace", scope(applied), succeeds=False)
    assert rejected["verification"]["report"]["report"]["status"] == "UNSUPPORTED", rejected

    workspace = client.call("create_package", {"name": "builtin", "language_version": "1.5.7.0.0"})
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "unregistered-simd", [
        {"op": "set_version", "version": "test-unregistered-simd", "expected_version": None},
        {"op": "put_contract", "id": "other_contract", "rules": [{"kind": "requires", "predicate": True}]},
        {"op": "put_function", "id": "wrapper", "signature": "(value: U8) -> Vector<U8,16>",
         "arch": "x86_64", "os": "linux", "canonical_body": "{ builtin__simd_splat_u8x16(value) }",
         "provided_contract": local("other_contract")},
        {"op": "put_interface", "id": "api", "name": "builtin.simd_splat_u8x16",
         "public_contract": local("other_contract")},
        {"op": "bind", "interface": local("api"), "implementation": local("wrapper"),
         "arch": "x86_64", "os": "linux", "expected_implementation": None},
    ]))
    rejected = client.call("commit_workspace", scope(applied), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = rejected["verification"]["failures"]
    assert any(row["kind"] == "primitive-conformance"
               and row["function"]["impl_hash"] == applied["identities"]["wrapper"] for row in failures), rejected


def check_native_concurrency(client, directory, capture, executable):
    run_timing.scenario(check_atomics, client, directory, capture, executable)
    run_timing.scenario(check_host_threads, client, directory, executable)


def check_exact_balance_output_admission(client, stdlib_version):
    workspace = client.call("create_package", {
        "name": "exact_balance_output", "language_version": "2.5.9.1.1",
    })
    workspace_id = workspace["workspace_id"]
    query = {"workspace_id": workspace_id}
    before = client.call("inspect_workspace", query)
    abi = "linux-x86_64-sysv"
    attempts = [
        ("historical-stream-package", {
            "op": "pin_dependency", "name": "stdlib", "version": stdlib_version, "expected_version": None,
        }, "UnsupportedProfile", "dependency language version differs"),
        ("foreign-writer-provider", {
            "op": "put_import", "id": "writer_provider",
            "provider": {"abi": abi, "linkage": "system_library", "library": "c"},
        }, "InvalidArguments", "operation requires an unsupported exact-layout capability"),
        ("inline-foreign-writer", {
            "op": "put_function", "id": "writer",
            "signature": "(fd: I32, src: &U8, count: U64) -> I64",
            "provided_contract": local("plain"), "arch": "x86_64", "os": "linux",
            "c_import": {"abi": abi, "linkage": "system_library", "library": "c", "symbol": "write"},
        }, "InvalidArguments", "exact-layout functions require a Linux x86-64 source implementation"),
    ]
    for key, operation, code, message in attempts:
        rejected = client.call("apply_change_set", apply_request(
            workspace_id, workspace["revision"], key, [
                {"op": "put_contract", "id": "plain", "rules": []}, operation,
            ],
        ), succeeds=False)
        assert (rejected["code"], rejected["message"]) == (code, message), rejected
        assert client.call("inspect_workspace", query) == before

    # The same workspace still admits an ordinary local exact scalar function.
    applied = client.call("apply_change_set", apply_request(
        workspace_id, workspace["revision"], "ordinary-local-source", [
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "status", "signature": "() -> I32", "canonical_body": "{ 2i32 }",
             "provided_contract": local("plain"), "arch": "x86_64", "os": "linux"},
        ],
    ))
    assert applied["revision"] == workspace["revision"] + 1, applied


def check_balance_transfer_deployment(executable, root):
    example = EXAMPLES / "0010-balance-transfer"
    dependencies = [PACKAGES / name for name in ("builtin", "syscalls", "darwin_io", "stdlib")]
    originals = {path: read_package(path) for path in [*dependencies, example]}
    with server(executable, root / "historical-balance-transfer") as client:
        for dependency in dependencies:
            client.call("import_package", {"path": str(dependency)})
        imported = client.call("import_package", {"path": str(example)})
        stdlib_version = json.loads(originals[PACKAGES / "stdlib"]["package.json"])["selection"]["version"]
        run_timing.scenario(check_exact_balance_output_admission, client, stdlib_version)
        for level in (0, 3):
            with run_timing.step("scenario", f"0010 historical CLI O{level}"):
                build = client.call("build_package", {"snapshot_id": imported["snapshot_id"],
                                                      "target": "linux-x86_64", "optimize": level == 3})
                check_balance_transfer(build["artifact"])

    run_timing.scenario(check_managed_balance_transfer, executable, root)
    run_timing.scenario(check_managed_balance_transfer, executable, root, True)
    run_timing.scenario(check_managed_driver_bundle, executable, root)
    from exact_managed_transfer_target import check_exact_account_invariant
    run_timing.scenario(check_exact_account_invariant, executable, root)
    assert all(read_package(path) == original for path, original in originals.items())


def exercise(executable, directory, qemu=None, suite="all"):
    if suite == "balance-transfer":
        run_timing.scenario(check_balance_transfer_deployment, executable, Path(directory))
        return
    compiler = Path(directory, "rustc")
    capture = Path(directory, "captured.rs")
    compile_tmp = Path(directory, "compiler-tmp")
    compile_tmp.mkdir()
    compiler.write_text(
        f"#!{sys.executable}\n"
        "import os, sys\n"
        "from pathlib import Path\n"
        "source = Path(sys.argv[-1]).resolve()\n"
        "assert source.parent.parent == Path(os.environ['TMPDIR']).resolve()\n"
        "Path(os.environ['LLMLANG_CAPTURE']).write_bytes(source.read_bytes())\n"
        "compiler = os.environ['LLMLANG_REAL_RUSTC']\n"
        "os.execv(compiler, [compiler, *sys.argv[1:]])\n",
        encoding="utf-8",
    )
    compiler.chmod(0o700)
    os.environ["LLMLANG_REAL_RUSTC"] = shutil.which(os.environ.get("RUSTC", "rustc"))
    os.environ["LLMLANG_CAPTURE"] = str(capture)
    os.environ["RUSTC"] = str(compiler)
    os.environ["TMPDIR"] = str(compile_tmp)

    builtin = PACKAGES / "builtin"
    dependency = PACKAGES / "syscalls"
    stdlib = PACKAGES / "stdlib"
    libc = PACKAGES / "libc"
    original_dependencies = {
        path: read_package(path)
        for path in (builtin, dependency, stdlib, libc)
    }
    state = Path(directory, "state")
    if suite in ("concurrency", "simd"):
        with server(executable, state) as client:
            if suite == "simd":
                # Keep the emulated F16C dispatch checks with the SIMD suite.
                run_timing.scenario(check_libm, client, directory, qemu)
                run_timing.scenario(check_simd, client, directory, capture, qemu)
            else:
                check_native_concurrency(client, directory, capture, executable)
        assert all(read_package(path) == original for path, original in original_dependencies.items())
        return

    with server(executable, state) as client:
        hello = EXAMPLES / "0001-hello-world"
        echo_args = EXAMPLES / "0002-echo"
        calculator = EXAMPLES / "0003-calculator"
        syscall_hello = EXAMPLES / "0009-syscall-hello-world"
        balance_transfer = EXAMPLES / "0010-balance-transfer"
        stdlib_io_syscalls = {
            hello: {"close", "fcntl", "write"},
            echo_args: {"close", "fcntl", "write"},
            calculator: {"close", "fcntl", "read", "write"},
            balance_transfer: {"close", "fcntl", "write"},
        }
        programs = sorted(EXAMPLES.glob("000[4-8]-syscall-*"))
        assert len(programs) == 5
        # Importing syscalls without builtin must fail with MissingDependency.
        # This is the first import of the run's shared catalog, so builtin is
        # guaranteed to be absent here regardless of anything later blocks do.
        missing = client.call("import_package", {"path": str(dependency)}, succeeds=False)
        assert missing["code"] == "MissingDependency", missing
        run_timing.scenario(check_libm, client, directory, qemu)
        client.call("import_package", {"path": str(PACKAGES / "linux_net")})
        net_exports = selected_exports(read_package(PACKAGES / "linux_net"))
        # Stdlib resolves its Linux backend through the merged syscalls
        # package, which the import loop below registers right before stdlib.
        for package in [builtin, dependency, stdlib, hello, echo_args, calculator, syscall_hello,
                        balance_transfer, *programs]:
            before = read_package(package)
            manifest = json.loads(before["manifest.json"])
            assert manifest["profile"] == "llmlang.spg.tables.v15", package
            assert manifest["language_version"] == "2.5.8.1.1", package
            assert all("profile" not in row and "typedSignature" not in row
                       for row in json.loads(before["contracts.json"]))
            assert re.fullmatch(r"[0-9a-f]{64}", manifest["language_component_registry_digest"])
            assert before["functions.dump"].startswith(b"LLSPG\x0b\r\n")
            assert all(row["functionSignatureContent"].startswith(("(", "<", "safe (", "unsafe ("))
                       for row in json.loads(before["function_signatures.json"]))
            if package == stdlib:
                client.call("import_package", {"path": str(PACKAGES / "darwin_io")})
            imported = client.call("import_package", {"path": str(package)})
            assert imported["verification_status"] == "unchecked"
            build = client.call("build_package", {
                "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
            })
            assert build["verification_status"] == "unchecked"
            artifact = Path(build["artifact"])
            assert artifact.is_file() and artifact.is_relative_to(Path(directory, "state", "artifacts"))
            generated_source = capture.read_text()
            generated = set(NATIVE_EXPORT.findall(generated_source))
            assert not list(compile_tmp.iterdir()), "temporary source directory survived the build"
            assert read_package(package) == before, package
            if package in (builtin, dependency, stdlib):
                assert "debug_artifact" not in build, build
            else:
                freestanding = package.name in {
                    "0001-hello-world", "0006-syscall-pipe-poll", "0008-syscall-tcp-echo", "0009-syscall-hello-world",
                }
                assert ("#![no_std]" in generated_source) == freestanding, package
                run_timing.scenario(check_executable, artifact, Path(build["debug_artifact"]), freestanding)
            if package == builtin:
                assert artifact.suffix == ".rlib" and not generated
                run_timing.scenario(check_builtin, artifact, build["exports"], directory)
                run_timing.scenario(check_slice_length, client)
                run_timing.scenario(check_pull_primitive, client)
                run_timing.scenario(check_position, client)
                run_timing.scenario(check_to_vec, client, imported["version"])
                run_timing.scenario(check_disjoint_slice_borrows, client)
                run_timing.scenario(check_mutable_cursor, client)
                run_timing.scenario(check_shared_slice_cursor, client)
                run_timing.scenario(check_zip, client)
                run_timing.scenario(check_filter, client, executable, state)
                run_timing.scenario(check_slice_split, client)
                builtin_symbols = build["exports"]
                declared = selected_exports(before)
                builtin_exports = {name: declared[name] for name in builtin_symbols}
                libc_runtime = {f"builtin.{operation}": declared[f"builtin.{operation}"] for operation in (
                    "libc_task_errno_slot", "libc_thread_errno_slot",
                )}
                assert libc_runtime.keys().isdisjoint(builtin_symbols)
                source_exports = {
                    name: impl for name, impl in declared.items()
                    if name not in builtin_symbols and name not in libc_runtime
                }
                assert len(declared) == 4 and not source_exports, (
                    len(declared), len(builtin_symbols), len(source_exports),
                )
                assert RETIRED_IO_EXPORTS.isdisjoint(declared), declared
                assert {"builtin.thread_pthread_create", "builtin.thread_pthread_join"}.isdisjoint(declared)
                assert {f"builtin.{mode}_f80" for mode in ("trunc", "floor", "ceil", "round_ties_even")}.isdisjoint(declared)
                assert set(declared) == {"builtin.syscall", "builtin.trap", *libc_runtime}, declared
                syscall_impl = builtin_exports["builtin.syscall"]
                assert not any(name.startswith("builtin.simd_") for name in declared)
                assert {row["implHash"] for row in json.loads(before["bindings.json"])
                        if (row["arch"], row["os"]) == ("x86_64", "linux")
                        } == {syscall_impl} | set(libc_runtime.values())
                functions = {row["implHash"]: row["canonicalBody"]
                             for row in json.loads(before["functions.json"])}
                ordinary = {name for name, impl in declared.items() if "builtin__" not in functions[impl]}
                assert not ordinary, ordinary
                assert "builtin.next" not in declared, declared
                continue

            reachable_builtin = {name for name, symbol in builtin_symbols.items()
                                 if re.search(rf"\bfn {symbol}\s*(?:<[^>]+>\s*)?\(", generated_source)}
            if package == dependency:
                syscall_snapshot = imported["snapshot_id"]
                assert {(row["arch"], row["os"]) for row in json.loads(before["bindings.json"])} == {("x86_64", "linux")}
                assert reachable_builtin == {"builtin.syscall"}
                raw_functions = json.loads((package / "functions.json").read_bytes())
                assert len(raw_functions) == 358
                assert all(row["canonicalBody"].startswith("{\n")
                           for row in raw_functions)
                assert all("builtin::syscall(" in row["canonicalBody"]
                           for row in raw_functions)
                assert all("builtin__" not in row["canonicalBody"] for row in raw_functions)
                obligations = json.loads((package / "verification_obligations.json").read_bytes())
                calls = [row for row in obligations if row["kind"] == "call_compatibility"]
                assert {row["callerImplHash"] for row in calls
                        if row["calleeImplHash"] == syscall_impl} == {
                    row["implHash"] for row in raw_functions}
                builtin_trap = builtin_exports["builtin.trap"]
                restorer, = (row["implHash"] for row in raw_functions
                             if "builtin::trap()" in row["canonicalBody"])
                extra, = (row for row in calls if row["calleeImplHash"] != syscall_impl)
                assert (extra["callerImplHash"], extra["calleeImplHash"]) == (restorer, builtin_trap)
                assert artifact.suffix == ".rlib"
                assert len(generated) == 355
                assert {"rt_sigreturn", "vfork", "uretprobe"}.isdisjoint(generated)
                run_timing.scenario(check_syscall_words, artifact, build["exports"], directory)
                linux_exports = selected_exports(before)
                continue

            if package == stdlib:
                run_timing.scenario(check_next, client)
                assert artifact.suffix == ".rlib"
                # Stdlib carries real LLMLang sources: its rlib compiles
                # the io wrappers and reaches builtin helpers, unlike the
                # retired 0.6.4 passthrough archive. The deep generated-source,
                # fault-injection, and consumer checks run in
                # check_source_stdlib_io below.
                assert "stdlib.write_bytes" not in selected_exports(before)
                run_timing.scenario(check_stdlib_source, artifact, build["exports"], directory)
                stdlib_exports = selected_exports(before)
                stdlib_catalog = imported
                client.call("import_package", {"path": str(libc)})
                libc_exports = selected_exports(original_dependencies[libc])
                continue

            functions = {row["implHash"]: row for row in json.loads(before["functions.json"])}
            main_binding, = json.loads(before["bindings.json"])
            main = functions[main_binding["implHash"]]
            assert (main_binding["arch"], main_binding["os"]) == ("", "")
            assert selected_exports(before) == {f"{package.name}.main": main["implHash"]}
            body = main["canonicalBody"]
            assert isinstance(body, str) and body.strip().startswith("{") and body.strip().endswith("}")
            assert "builtin__" not in body
            assert "typedSignature" not in main
            signatures = json.loads((package / "function_signatures.json").read_bytes())
            signature = next(row for row in signatures
                             if row["functionSignatureHash"] == main["functionSignatureHash"])
            assert signature["functionSignatureContent"].endswith(" -> ExitStatus")
            obligations = json.loads((package / "verification_obligations.json").read_bytes())
            assert all(row["callerImplHash"] in functions for row in obligations)
            obligations = [row for row in obligations if row["kind"] == "call_compatibility"]
            main_obligations = [row for row in obligations if row["callerImplHash"] == main["implHash"]]
            if package == balance_transfer:
                assert len(obligations) == len(main_obligations) + 1
            else:
                assert obligations == main_obligations
            main_object = read_object(
                client, f"llmlang://snapshot/{imported['snapshot_id']}/object/functions/{main['implHash']}",
            )
            assert main_object["row"]["canonical_body"] == body
            assert {link["uri"].rsplit("/", 1)[-1].replace("%3A", ":")
                    for link in main_object["outgoing"] if link["relation"] == "Callee"} == {
                        row["calleeImplHash"] for row in main_obligations
                    }
            callee_pins = {row["calleeImplHash"] for row in main_obligations}
            linux_calls = {name.rsplit(".", 1)[-1] for name, impl in linux_exports.items()
                           if impl in callee_pins}
            builtin_calls = {name for name, impl in builtin_exports.items() if impl in callee_pins}
            source_calls = {name for name, impl in source_exports.items()
                            if name not in builtin_exports and impl in callee_pins}
            assert source_calls == {
                f"builtin.{name}" for name in re.findall(r"\bbuiltin\s*::\s*(\w+)\s*\(", body)
                if f"builtin.{name}" not in builtin_exports
            }, (package, source_calls)
            stdlib_calls = {name for name, impl in stdlib_exports.items() if impl in callee_pins}
            assert stdlib_calls == {
                re.sub(r"\s*::\s*", ".", name)
                for name in re.findall(r"\bstdlib(?:\s*::\s*\w+)+(?=\s*\()", body)
            }, (package, stdlib_calls)
            net_calls = {name for name, impl in net_exports.items() if impl in callee_pins}
            assert net_calls == set(re.findall(r"\blinux_net\s*::\s*(\w+)\s*\(", body)), (package, net_calls)
            libc_calls = {name for name, impl in libc_exports.items() if impl in callee_pins}
            expected_libc = {"libc.errno_message"} if package.name in {"0004-syscall-echo", "0005-syscall-copy"} else set()
            assert libc_calls == expected_libc, (package, libc_calls)
            local_calls = callee_pins & functions.keys()
            assert (len(linux_calls) + len(builtin_calls) + len(source_calls) + len(stdlib_calls) + len(net_calls) + len(libc_calls) + len(local_calls)
                    == len(callee_pins)), (package, obligations)
            reachable_linux = linux_calls
            if package in stdlib_io_syscalls:
                assert not linux_calls and "builtin.write" not in builtin_calls, package
                assert "syscalls" not in manifest["dependencies"], package
                assert {"stdlib.io.stdout", "stdlib.io.write_all"} <= stdlib_calls, package
                reachable_linux = stdlib_io_syscalls[package]
            assert generated == reachable_linux, (package, generated, reachable_linux)
            expected_builtin = builtin_calls | ({"builtin.syscall"} if reachable_linux else set())
            if libc_calls or {"stdlib.join", "stdlib.to_vec", "stdlib.cstring_from_bytes"} & stdlib_calls:
                expected_builtin.add("builtin.trap")
            assert reachable_builtin == expected_builtin, (package, reachable_builtin, expected_builtin)
            payload = bytes(range(256)) * 83 + b"\x00\xff"
            if package == hello:
                check_native_edits(client, imported["snapshot_id"], main, before, callee_pins)
            elif package == syscall_hello:
                assert callee_pins == {linux_exports["syscalls.write"]}
                run_timing.scenario(check_syscall_contracts, client, syscall_snapshot, imported["snapshot_id"], main, linux_exports)
                run_timing.scenario(check_clone_x86_64_abi, client, executable, directory, syscall_snapshot)
            if package in (hello, syscall_hello):
                assert execute(artifact) == (0, b"Hello, world!\n")
                assert execute(artifact, "ignored", data=b"ignored") == (0, b"Hello, world!\n")
                with open("/dev/full", "wb") as full:
                    assert execute(artifact, stdout=full) == (1, None)
                read_end, write_end = os.pipe()
                os.close(read_end)
                try:
                    assert execute(artifact, stdout=write_end) == (1, None)
                finally:
                    os.close(write_end)
            elif package == echo_args:
                assert not source_calls and {"stdlib.join", "stdlib.push_value"} <= stdlib_calls
                assert execute(artifact) == (0, b"\n")
                assert execute(artifact, b"\xff", b"", "two words") == (0, b"\xff  two words\n")
            elif package == calculator:
                assert "stdlib.iter_mut" in stdlib_calls
                assert {"stdlib.io.stdin", "stdlib.io.read", "stdlib.io.stderr", "stdlib.next"} <= stdlib_calls
                assert len(local_calls) == 4
                run_timing.scenario(check_calculator, artifact)
            elif package == balance_transfer:
                assert "stdlib.iter_mut" in stdlib_calls
                assert {"stdlib.is_ascii_digit", "stdlib.is_empty", "stdlib.and_then",
                        "stdlib.io.stderr"} <= stdlib_calls
                assert len(local_calls) == 3 and main["implHash"] not in local_calls
                run_timing.scenario(check_balance_transfer, artifact)
            elif package.name == "0004-syscall-echo":
                read_impl = linux_exports["syscalls.read"]
                wrapper = next(link for link in main_object["outgoing"]
                               if link["relation"] == "Callee"
                               and link["uri"].rsplit("/", 1)[-1].replace("%3A", ":") == read_impl)
                wrapper_object = read_object(client, wrapper["uri"])
                assert any(link["relation"] == "Callee"
                           and link["uri"].rsplit("/", 1)[-1].replace("%3A", ":") == syscall_impl
                           for link in wrapper_object["outgoing"])
                assert execute(artifact) == (0, b"")
                assert execute(artifact, data=payload) == (0, payload)
                read_end, write_end = os.pipe()
                os.close(read_end)
                try:
                    assert execute(artifact, data=b"broken output", stdout=write_end, errno=32) == (1, None)
                finally:
                    os.close(write_end)
            elif package.name == "0005-syscall-copy":
                assert stdlib_calls == {"stdlib.cstring_from_bytes"}, (package, stdlib_calls)
                path = Path(directory, "source")
                path.write_bytes(payload)
                dest = Path(directory, "destination")
                assert execute(artifact, path, dest) == (0, b"")
                assert dest.read_bytes() == payload
                assert execute(artifact, path, dest, errno=17) == (1, b"")
                assert dest.read_bytes() == payload
                assert execute(artifact, path, Path(directory, "missing", "destination"), errno=2) == (1, b"")
                limited = Path(directory, "limited")
                assert execute(artifact, path, limited, errno=27, preexec_fn=limit_file_size) == (1, b"")
                assert limited.read_bytes() == payload[:FILE_LIMIT]
                path.write_bytes(b"")
                empty = Path(directory, "empty")
                assert execute(artifact, path, empty) == (0, b"")
                assert empty.read_bytes() == b""
            elif package.name == "0007-syscall-child":
                assert execute(artifact) == (23, b"")
            elif package.name == "0008-syscall-tcp-echo":
                assert execute(artifact) == (0, b"LLMLang TCP echo\x00\xff\n")
            else:
                assert execute(artifact) == (0, b"")
        run_timing.scenario(check_byte_prefix, client)
        run_timing.scenario(check_stdlib_seek_edit, client, directory, stdlib_catalog)
        run_timing.scenario(check_byte_join, client, stdlib_catalog)
        run_timing.scenario(check_decimal, client, directory)
        run_timing.scenario(check_owned_utf8, client, directory)
        run_timing.scenario(check_owned_text, client, stdlib_catalog)
        run_timing.scenario(check_source_stdlib_io, client, directory, capture, PACKAGES / "stdlib")
        run_timing.scenario(check_stdlib_write_progress, client, directory, stdlib_catalog)
        run_timing.scenario(check_stdlib_read_interruption, client, directory, stdlib_catalog)
        run_timing.scenario(check_stdlib_stdout_write_errors, client, stdlib_catalog)
        run_timing.scenario(check_stdlib_stdout_nonblocking_progress, client, stdlib_catalog)
        if suite == "all":
            run_timing.scenario(check_simd, client, directory, capture, qemu)
        run_timing.scenario(check_errno_message, client)
        if suite == "all":
            check_native_concurrency(client, directory, capture, executable)
        assert all(read_package(path) == original for path, original in original_dependencies.items())
    run_timing.scenario(check_syscall_file_abi, executable, Path(directory), state)
    run_timing.scenario(check_managed_balance_transfer, executable, Path(directory))
    run_timing.scenario(check_managed_balance_transfer, executable, Path(directory), True)
    run_timing.scenario(check_managed_driver_bundle, executable, Path(directory))
    from exact_composed_construction_target import check_exact_composed_construction
    from exact_construction_target import check_exact_construction
    from exact_c_abi_target import check_exact_c_abi
    from exact_host_borrow_target import check_exact_host_borrows
    from exact_parent_layout_target import check_exact_parent_layout
    from exact_layout_target import check_exact_layouts
    from exact_managed_transfer_target import check_exact_account_invariant, check_exact_managed_transfer
    from exact_private_observation_target import (
        check_exact_parent_observation, check_exact_private_observation,
        check_exact_transitive_parent_observation, check_exact_two_parent_observation,
    )
    from exact_state_contract_target import check_exact_state_contracts
    from managed_layout_migration import check_managed_layout_migration

    run_timing.scenario(check_exact_layouts, executable, Path(directory))
    run_timing.scenario(check_exact_c_abi, executable, Path(directory))
    run_timing.scenario(check_exact_host_borrows, executable, Path(directory))
    run_timing.scenario(check_exact_parent_layout, executable, Path(directory))
    run_timing.scenario(check_exact_state_contracts, executable, Path(directory))
    run_timing.scenario(check_exact_construction, executable, Path(directory))
    run_timing.scenario(check_exact_composed_construction, executable, Path(directory))
    run_timing.scenario(check_exact_private_observation, executable, Path(directory))
    run_timing.scenario(check_exact_parent_observation, executable, Path(directory))
    run_timing.scenario(check_exact_transitive_parent_observation, executable, Path(directory))
    run_timing.scenario(check_exact_two_parent_observation, executable, Path(directory) / "exact-two-parents")
    run_timing.scenario(check_managed_layout_migration, executable, executable, Path(directory))
    run_timing.scenario(check_exact_managed_transfer, executable, Path(directory))
    run_timing.scenario(check_exact_account_invariant, executable, Path(directory))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--qemu", help="Run the SIMD artifact with SSE4a enabled and disabled")
    parser.add_argument("--suite", choices=("all", "packages", "concurrency", "simd", "balance-transfer"), default="all",
                        help="Select all scenarios, package, concurrency, SIMD, or 0010 deployment checks")
    args = parser.parse_args()
    label = "native-build-e2e" if args.suite == "all" else f"native-build-e2e-{args.suite}"
    with run_timing.run(label), tempfile.TemporaryDirectory() as directory:
        try:
            exercise(args.server.resolve(), directory, args.qemu, args.suite)
        finally:
            shutdown_suite_daemons()
    if args.suite == "all":
        print("Native package build, reachability, execution, and read-only package checks passed")
    else:
        print(f"Native MCP suite passed ({args.suite})")
