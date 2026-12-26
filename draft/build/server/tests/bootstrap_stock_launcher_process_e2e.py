"""Author the scalar-status helper and run the ordinary stock compiler launcher."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_current_cold_boundary_e2e import call_projection_cases
from bootstrap_current_frame_preflight_e2e import COMPILER, TARGET, stock_launcher
from bootstrap_first_block_validator_leaves_e2e import restore
from bootstrap_lowering_e2e import EXPECTED_OFFSET
from bootstrap_ordinary_validator_boundary_e2e import refuse_edit
from bootstrap_project_subcommands_e2e import CAPACITY, CAPACITY_LSX, OFFSET
from bootstrap_renderer_reference import render
from bootstrap_spg_framing_e2e import field_bytes
from bootstrap_stock_launcher_closure_e2e import HELPER as ARCHIVED_HELPER
from bootstrap_stock_launcher_closure_e2e import bounded_launcher, function, selected
from bootstrap_stock_launcher_e2e import operations
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from unified_cycle_e2e import publish, verify
from unified_first_block_e2e import open_workspace, package_tables
from unified_framing_vector_e2e import PLAIN, source
from unified_size_spelling_e2e import apply, digest
from unified_stdlib_byte_sequence_e2e import clean_git_package

HELPER = "dc5adbe5747c0d127b2331a7c8b556b6f3615fba38b58743a9f1932070277d88"
HELPER_SIGNATURE = '(frame: ByteSlice, implementation: ByteSlice, contract: ByteSlice, output: "&mut Allocation<U8>") -> U8'
HELPER_SOURCE = r'''
{
    let no_callee = 255_u8;
    if !bootstrap_rust_compiller::validator(frame, no_callee) { return 1; }
    let reservation: Option<Allocation<U8>> = allocation::try_values(164931);
    let destination = match reservation { Some(owner) => owner, None => return 2 };
    let rendered = match bootstrap_rust_compiller::render_reserved(frame, false, no_callee, destination) {
        Ok(owner) => owner, Err(status) => return status,
    };
    let source = allocation::into_values(rendered);
    let prefix = b"pub fn scalar";
    let width = slice::len(prefix);
    if slice::len(&source[..]) <= width || &source[..width] != prefix { return 1; }
    let suffix = &source[width..];
    let mut remaining = allocation::capacity(output) - allocation::len(output);
    if remaining < 11 { return 2; }
    remaining -= 11;
    if slice::len(implementation) > remaining { return 2; }
    remaining -= slice::len(implementation);
    if slice::len(contract) > remaining { return 2; }
    remaining -= slice::len(contract);
    if slice::len(suffix) > remaining { return 2; }
    if !stdlib::append_bytes(output, b"fn pinned_") { return 2; }
    if !stdlib::append_bytes(output, implementation) { return 2; }
    if !stdlib::append_bytes(output, b"_") { return 2; }
    if !stdlib::append_bytes(output, contract) { return 2; }
    if !stdlib::append_bytes(output, suffix) { return 2; }
    0
}
'''

MAIN_HELPER = r'''
{
    if !bootstrap_rust_compiller::validator(&projected[..], no_callee) { return 1; }
    let implementation = &args[1][..];
    let contract = &args[2][..];
    let limit: USize = 9223372036854775807;
    let mut needed: USize = 164942;
    if slice::len(implementation) > limit - needed { return 2; }
    needed += slice::len(implementation);
    if slice::len(contract) > limit - needed { return 2; }
    needed += slice::len(contract);
    let reservation: Option<Allocation<U8>> = allocation::try_values(needed);
    let mut owner = match reservation { Some(owner) => owner, None => return 2 };
    let status = bootstrap_rust_compiller::project_helper(&projected[..], implementation, contract, &mut owner);
    if status != 0 { return status as I32; }
    allocation::into_values(owner)
}
'''

@contextmanager
def session(server, path, backend="file", *, env=None, request_timeout=480, startup_timeout=10):
    with daemon(server, "--state-dir", path, "--state-store", backend, env=env, shutdown_timeout=60,
                startup_timeout=startup_timeout) as (url, token):
        with connect_http(url, token=token, timeout=request_timeout) as connection:
            yield TestSession(connection, path)


def main_source():
    _, signature, old = stock_launcher()
    old_helper = (r"match bootstrap_rust_compiller::project_helper\([^)]*\)"
                  r" \{ Ok\(owner\) => allocation::into_values\(owner\), Err\(status\) => return status as I32, \}")
    body, count = re.subn(old_helper, lambda _: MAIN_HELPER, bounded_launcher(old))
    assert count == 1
    return signature, body


def record(client, name, implementation, names):
    row = package_tables(client, COMPILER)["functions"][implementation]
    assert selected(package_tables(client, COMPILER), name) == implementation
    assert row["canonicalTextVersion"] == 1
    assert all(term in row["canonicalBody"] for term in names)
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
    assert implementation == digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
        "provided_contract_hash": row["providedContractHash"], **TARGET,
    })
    return row


def author_helper(client):
    workspace = open_workspace(client, COMPILER)
    changed = HELPER_SOURCE.replace("if slice::len(suffix) > remaining", "if slice::len(suffix) > remaining + 1")
    refuse_edit(client, workspace, "helper-capacity-control", [
        PLAIN, *function("project_helper", HELPER_SIGNATURE, changed, target=TARGET),
    ], "changed its checked reserve, capacity or prefix rewrite")
    staged = apply(client, workspace, "author-borrowed-project-helper", [
        PLAIN, *function("project_helper", HELPER_SIGNATURE, HELPER_SOURCE, target=TARGET),
    ])
    identity = staged["identities"]["project_helper"]
    assert identity == HELPER
    evidence = verify(client, staged)["report"]["report"]["ordinary_project_helper"][identity]
    assert evidence["status"] == "CHECKED_LINKED_RUST"
    publication = publish(client, staged)
    return publication, record(client, "project_helper", identity, ("remaining", "implementation", "suffix"))


def author_main(client, *, large_window=False):
    workspace = open_workspace(client, COMPILER)
    signature, body = main_source()
    if large_window:
        assert body.count("98305") == 2
        body = body.replace("98305", "131073")
        refuse_edit(client, workspace, "mismatched-receive-window",
                    operations(signature, body.replace("11 => 131073", "11 => 131074")))
    for key, before, after in (
        ("lose-status", "return status as I32", "return 0"),
        ("borrow", "&mut owner", "&owner"),
        ("unused-links", "&links[..written]", "&links[..]"),
        ("dispatch-order", '6 if &args[0][..] == b"project-projector"',
         '5 if &args[0][..] == b"project-projector"'),
    ):
        assert before in body
        refused = refuse_edit(client, workspace, key, operations(signature, body.replace(before, after, 1)))
        assert refused["code"] in {"InvalidArguments", "ValidationFailed"}, refused
    refuse_edit(client, workspace, "stale-helper-binding", [{
        "op": "unbind", "name": f"{COMPILER}.project_helper", "expected_implementation": ARCHIVED_HELPER, **TARGET,
    }], "export binding: expected")
    staged = apply(client, workspace, "author-stock-main", operations(signature, body))
    identity = staged["identities"]["main"]
    evidence = verify(client, staged)["report"]["report"]["ordinary_compiler_launcher"][identity]
    assert evidence["status"] == "CHECKED_LINKED_RUST"
    publication = publish(client, staged)
    return publication, record(client, "main", identity, ("written", "projected", "reservation")), evidence


def projection_input(command, identity):
    row, signature, body = source(COMPILER, identity)
    contract, signature_hash = row["providedContractHash"], row["functionSignatureHash"]
    fields = (identity, body, contract, signature_hash, row["arch"], row["os"], signature_hash, signature)
    return [command, identity, contract, signature_hash], field_bytes([field.encode() for field in fields])


def mode_three():
    args, data = projection_input("project-helper", OFFSET)
    contract = args[2]
    records = EXPECTED_OFFSET.removeprefix(b"LO1\x01")[:-7]
    # Independent lowered operand oracle, dropping the type and failure
    # columns and restoring the branch targets counted in the source.
    projected = bytearray(b"LSX\x01")
    for start in range(0, len(records), 7):
        opcode, _, _, first, second, third, fourth = records[start:start + 7]
        projected.extend((opcode, first, second, third, fourth))
    expected = render(bytes(projected), False, 255)
    assert expected.startswith(b"pub fn scalar")
    expected = f"fn pinned_{OFFSET}_{contract}".encode() + expected[len(b"pub fn scalar"):]
    return args, data, expected


def execute(artifact, observer, root):
    single = b"LSW\0c\0\0\0\0"
    helper = b"LSW\0c\0\0\0\x07"
    paired = b"LSC" + len(helper).to_bytes(2, "big") + helper + single
    args, helper_data, helper_expected = mode_three()
    guard_args, guard_data = projection_input("project-guard", CAPACITY)
    cases = [
        ([], single, 0, render(single, False, 255), None),
        ([], paired, 0, render(helper, True, 255) + render(single, False, helper[3]), None),
        ([], b"", 1, b"", None), ([], b"\0" * 1285, 1, b"", None),
        ([], single, 2, b"", 164931), ([], paired, 2, b"", 329862),
        (args, helper_data, 0, helper_expected, None),
        (guard_args, guard_data, 0, CAPACITY_LSX, None),
        (args, helper_data[:-1], 1, b"", None),
        (args, helper_data, 2, b"", 164942 + len(args[1]) + len(args[2])),
        (args, helper_data, 2, b"", 164931),
        (["project-helper"], helper_data, 1, b"", None),
        (["project-validator", *args[1:], *(["0" * 64] * 7), "short"], b"x", 1, b"", None),
    ]
    call_cases = list(call_projection_cases())
    filtered = [case for case in call_cases if case[2]][:4] + [case for case in call_cases if not case[2]][:2]
    for _, data, expected in filtered:
        cases.append((["project-call"], data, 0 if expected else 1, expected, None))
    for arguments, data, status, output, deny in cases:
        env = os.environ.copy()
        if deny:
            env.update(LD_PRELOAD=str(observer), LLMLANG_TEST_DENY_BYTES=str(deny))
        run = subprocess.run([artifact, *arguments], input=data, capture_output=True, env=env, timeout=15)
        marker = b"launcher reservation denied\n" if deny else b""
        assert (run.returncode, run.stdout, run.stderr) == (status, output, marker), (arguments, deny, run)
    with open("/dev/null", "rb") as read_only:
        for allocation in (164942 + len(args[1]) + len(args[2]), 164931):
            env = {**os.environ, "LD_PRELOAD": str(observer), "LLMLANG_TEST_DENY_BYTES": str(allocation)}
            denial = subprocess.run([artifact, *args], input=helper_data, stdout=read_only,
                                    stderr=subprocess.PIPE, env=env, timeout=15)
            assert (denial.returncode, denial.stderr) == (2, b"launcher reservation denied\n"), denial
    fd = os.open(root, os.O_RDONLY | os.O_DIRECTORY)
    try:
        run = subprocess.run([artifact, "project-call"], stdin=fd, capture_output=True, timeout=15)
        assert (run.returncode, run.stdout, run.stderr) == (2, b"", b""), run
    finally:
        os.close(fd)
    with open("/dev/full", "wb") as sink:
        run = subprocess.run([artifact, *args], input=helper_data, stdout=sink, stderr=subprocess.PIPE, timeout=15)
        assert (run.returncode, run.stderr) == (2, b""), run


def trace_cleanup(artifact, observer, directory, *, frame=False):
    """Observe File release order and a single interrupted input read."""
    if frame:
        args, data = [], b"LSW\0c\0\0\0\0"
        expected = render(data, False, 255)
        denials = (("output", 164931),)
    else:
        args, data, expected = mode_three()
        denials = (("output", 164942 + len(args[1]) + len(args[2])), ("scratch", 164931))

    def trace(name, *, extra=(), **process):
        log = directory / f"{name}.strace"
        result = subprocess.run([
            "strace", "-qq", "-e", "trace=close,fcntl,read,write,exit_group", *extra,
            "-o", log, artifact, *args,
        ], timeout=15, **process)
        lines = log.read_text().splitlines()

        def acquisition(stream):
            pattern = rf"fcntl\({stream}, F_DUPFD_CLOEXEC, 3\)\s+= (\d+)"
            return [(index, int(match[1])) for index, line in enumerate(lines)
                    if (match := re.match(pattern, line))]

        def release(acquired):
            start, descriptor = acquired
            closed, = [index for index, line in enumerate(lines) if index > start
                       and re.match(rf"close\({descriptor}\)\s+= 0", line)]
            return closed

        (stdin,) = acquisition(0)
        stdout = acquisition(1)
        closed_input = release(stdin)
        assert all(release(output) < closed_input for output in stdout), lines
        return result, lines, stdin, stdout

    run, lines, (opened, descriptor), stdout = trace("success", input=data, capture_output=True)
    assert len(stdout) == 1 and (run.returncode, run.stdout, run.stderr) == (0, expected, b"")
    first_read = next(index for index, line in enumerate(lines)
                      if index > opened and line.startswith(f"read({descriptor},"))
    ordinal = sum(line.startswith("read(") for line in lines[:first_read + 1])
    run, lines, (_, descriptor), stdout = trace(
        "interrupted", extra=("-e", f"inject=read:error=EINTR:when={ordinal}"),
        input=data, capture_output=True,
    )
    assert len(stdout) == 1 and (run.returncode, run.stdout, run.stderr) == (0, expected, b"")
    assert sum(line.startswith(f"read({descriptor},") and "EINTR" in line and "(INJECTED)" in line
               for line in lines) == 1

    for name, size in denials:
        run, lines, (acquired, descriptor), stdout = trace(
            name, extra=("-E", f"LD_PRELOAD={observer}", "-E", f"LLMLANG_TEST_DENY_BYTES={size}"),
            input=data, capture_output=True,
        )
        assert not stdout and (run.returncode, run.stdout, run.stderr) == (2, b"", b"launcher reservation denied\n")
        marker, = [index for index, line in enumerate(lines)
                   if line.startswith('write(2, "launcher reservation denied')]
        closed, = [index for index, line in enumerate(lines) if index > acquired
                   and re.match(rf"close\({descriptor}\)\s+= 0", line)]
        assert acquired < marker < closed, lines

    with open("/dev/full", "wb") as sink:
        run, lines, _, stdout = trace("write-error", input=data, stdout=sink, stderr=subprocess.PIPE)
        (_, descriptor), = stdout
        assert (run.returncode, run.stderr) == (2, b"")
        assert any(line.startswith(f"write({descriptor},") and "ENOSPC" in line for line in lines)
    handle = os.open(directory, os.O_DIRECTORY | os.O_RDONLY)
    try:
        run, lines, (_, descriptor), stdout = trace("read-error", stdin=handle, capture_output=True)
        assert not stdout and (run.returncode, run.stdout, run.stderr) == (2, b"", b"")
        assert any(line.startswith(f"read({descriptor},") and "EISDIR" in line for line in lines)
    finally:
        os.close(handle)


def run(server, catalog, capture, work, published=None, output=None, trace_io=False):
    base = json.loads((catalog / "replay.json").read_text())
    if published is None:
        projectors = json.loads((capture / "receipt.json").read_text())
        with session(server, work / "author") as client:
            restore(client, catalog, base, owner=(capture / "archive" / "checkout" / COMPILER,
                                                  projectors["publication"]))
            _, helper = author_helper(client)
            publication, main, evidence = author_main(client)
            archive = clean_git_package((output or work) / "launcher-archive", publication)
        if output:
            (output / "receipt.json").write_text(json.dumps({
                "publication": publication, "main": main, "evidence": evidence,
                "helper": helper, "archive": str(archive),
            }, sort_keys=True))
    else:
        receipt = json.loads(published.read_text())
        archive = Path(receipt["archive"])
        publication, main, evidence, helper = (receipt[key] for key in ("publication", "main", "evidence", "helper"))
    print("Published", publication["version_hash"], main["implHash"], flush=True)
    observer = work / "reservation_fault.so"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--crate-type=cdylib",
                    Path(__file__).with_name("fixtures") / "bootstrap_launcher_reservation_fault.rs",
                    "-o", observer], check=True, timeout=60)

    def cold(store):
        with session(server, work / store, store) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            restore(client, catalog, base, owner=(archive, publication))
            assert record(client, "project_helper", HELPER, ("suffix",)) == helper
            assert record(client, "main", main["implHash"], ("written",)) == main
            for optimize in (False, True):
                built = client.call("build_package", {
                    "package_name": COMPILER, "target": "linux-x86_64", "optimize": optimize,
                    "expected_version_hash": publication["version_hash"], "expected_imports": publication["imports"],
                })
                assert built["ordinary_compiler_launcher"][main["implHash"]] == evidence
                assert built["build_inputs"]["generated_source_sha256"] == evidence["subject"]["rust_sha256"]
                execute(built["artifact"], observer, work)
                if trace_io:
                    traces = (output or work) / "traces" / store / f"o{3 if optimize else 0}"
                    traces.mkdir(parents=True)
                    trace_cleanup(built["artifact"], observer, traces)
                print(store, f"O{3 if optimize else 0}", "executed stock main", flush=True)

    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(cold, ("file", "sqlite")))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("first_block", type=Path)
    parser.add_argument("projector_capture", type=Path)
    parser.add_argument("--publication-receipt", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--trace-io", action="store_true")
    args = parser.parse_args()
    output = args.output.resolve() if args.output else None
    if output:
        output.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix="ordinary-stock-launcher-") as directory:
        run(args.server.resolve(strict=True), args.first_block.resolve(strict=True),
            args.projector_capture.resolve(strict=True), Path(directory), args.publication_receipt, output, args.trace_io)
