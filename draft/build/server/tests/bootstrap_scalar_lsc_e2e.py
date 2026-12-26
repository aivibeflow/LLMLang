"""Exercise LSC calls against an independently authored LLMLang SPG fixture."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_scalar_e2e import COMPILER, PACKAGES, kernel, run_rust
from bootstrap_scalar_lsx_e2e import constant, program, record
from bootstrap_scalar_lsw_e2e import wide_program
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


INTERFACE = "scalar_call_fixture.compute"
SIGNATURE = "(left: I32, right: I32) -> I32"
EXAMPLES = b"""
    assert_eq!(scalar(9, 20), Some(12));
    assert_eq!(scalar(30, -7), Some(-36));
    assert_eq!(scalar(-1, i32::MAX), None);
    assert_eq!(scalar(0, i32::MAX), None);
"""


def frame(helper, caller):
    return b"LSC" + len(helper).to_bytes(2, "big") + helper + caller


def call(target=0, first=0, second=0):
    return bytes((ord("C"), target, first, second, 0))


def publish_llmlang_reference(client):
    workspace = client.call("create_package", {
        "name": "scalar_call_fixture", "language_version": "2.5.8.1.1",
    })
    workspace_id = workspace["workspace_id"]
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    first = client.call("apply_change_set", apply_request(workspace_id, workspace["revision"], "helper", [
        {"op": "set_version", "version": "1", "expected_version": None},
        plain,
        {
            "op": "put_function", "id": "subtract", "signature": SIGNATURE,
            "canonical_body": "{ return left - right; }", "provided_contract": local("plain"),
        },
    ]))
    helper = first["identities"]["subtract"]
    required = first["identities"]["plain"]
    second = client.call("apply_change_set", apply_request(workspace_id, first["revision"], "caller", [
        plain,
        {
            "op": "put_function", "id": "compute", "signature": SIGNATURE,
            "canonical_body": (
                f'{{ let delta = call("{helper}", "{required}", right, left); return delta + 1_i32; }}'
            ),
            "provided_contract": local("plain"),
        },
        {"op": "put_interface", "id": "api", "name": INTERFACE, "public_contract": local("plain")},
        {"op": "bind", "interface": local("api"), "implementation": local("compute"),
         "expected_implementation": None},
    ]))
    return client.call("commit_workspace", scope(second))


def check_llmlang_reference(client, work):
    snapshot = publish_llmlang_reference(client)
    reference = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64"})
    symbol = reference["exports"][INTERFACE]
    source = work / "reference.rs"
    source.write_bytes(
        f"fn scalar(left: i32, right: i32) -> Option<i32> {{\n"
        f"    llmlang_native::{symbol}(left, right).ok()\n"
        f"}}\nfn main() {{\n".encode()
        + EXAMPLES + b"}\n"
    )
    executable = work / "reference"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021",
        "--extern", f"llmlang_native={reference['artifact']}", str(source), "-o", str(executable),
    ], check=True, timeout=30)
    subprocess.run([executable], check=True, timeout=10)


def check_calls(artifact, work):
    helper = wide_program(record("p"), record("p", 1), record("-", 0, 1), arity=2)
    caller = wide_program(record("p"), record("p", 1), call(first=1), constant(1), record("+", 2, 3), arity=2)
    module = frame(helper, caller)
    rust = kernel(artifact, module)
    assert rust == kernel(artifact, module)
    assert rust == b"""fn helper(p0: i32, p1: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = p1;
    let v02: i32 = v00.checked_sub(v01)?;
    Some(v02)
}
pub fn scalar(p0: i32, p1: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = p1;
    let v02: i32 = helper(v01, v00)?;
    let v03: i32 = 0x00000001_u32 as i32;
    let v04: i32 = v02.checked_add(v03)?;
    Some(v04)
}
""", rust
    run_rust(work, rust, EXAMPLES)

    # A call inside a skipped guard cannot execute the helper's overflow.
    helper = wide_program(record("p"), constant(1), record("+", 0, 1), arity=1)
    caller = wide_program(
        record("p"), constant(0), record("<", 1, 0), record("b", 2, 6),
        call(), record("r", 4), constant(7),
        arity=1,
    )
    run_rust(work, kernel(artifact, frame(helper, caller)), b"""
    assert_eq!(scalar(3), Some(4));
    assert_eq!(scalar(i32::MAX), None);
    assert_eq!(scalar(0), Some(7));
    """)

    overflow = wide_program(constant(2**31 - 1), constant(1), record("+", 0, 1))
    for condition, expected in ((0, b"Some(7)"), (1, b"None")):
        caller = wide_program(
            record("t", condition), record("b", 0, 4), call(), record("r", 2), constant(7),
        )
        run_rust(work, kernel(artifact, frame(overflow, caller)), b"assert_eq!(scalar(), " + expected + b");")

    # Two inner headers and the frame consume 13 bytes. The largest complete
    # frame has 254 records, still within the existing 1285-byte read buffer.
    helper = wide_program(constant(1))
    chain = [record("+", previous, 0) for previous in range(252)]
    largest = frame(helper, wide_program(call(), *chain))
    assert len(largest) == 1283
    run_rust(work, kernel(artifact, largest), b"assert_eq!(scalar(), Some(253));")
    kernel(artifact, largest + constant(0), status=1)


def check_rejections(artifact):
    zero = constant(0)
    helper = wide_program(zero)
    unary = wide_program(record("p"), arity=1)
    binary = wide_program(record("p"), record("p", 1), record("+", 0, 1), arity=2)
    caller = wide_program(call())
    cases = {
        "no envelope": wide_program(caller[4:]),
        "incomplete length": b"LSC\x00",
        "zero helper length": b"LSC\x00\x00" + helper + caller,
        "out-of-range helper length": b"LSC\xff\xff" + helper + caller,
        "missing caller": frame(helper, b""),
        "trailing partial record": frame(helper, caller + b"c"),
        "wrong helper profile": frame(program(zero), caller),
        "wrong caller profile": frame(helper, program(zero)),
        "malformed helper": frame(wide_program(record("p", 1), arity=1), caller),
        "recursive helper": frame(wide_program(call()), caller),
        "unknown target": frame(helper, wide_program(call(1))),
        "zero-argument payload": frame(helper, wide_program(zero, call(first=1))),
        "noncanonical padding": frame(helper, wide_program(b"C\x00\x00\x00\x01")),
        "one-argument padding": frame(unary, wide_program(zero, call(second=1))),
        "missing visible argument": frame(unary, wide_program(call(), zero)),
        "forward argument": frame(unary, wide_program(call(first=1), zero)),
        "Bool argument": frame(unary, wide_program(record("t", 1), call())),
        "U8 argument": frame(unary, wide_program(record("u", 1), call())),
        "array argument": frame(unary, wide_program(record("a", 0), call())),
        "bad second argument": frame(binary, wide_program(zero, record("t", 1), call(second=1))),
        "branch-local argument after guard": frame(unary, wide_program(
            record("t", 0), record("b", 0, 4), zero, record("r", 2), call(first=2),
        )),
        "unknown target in skipped guard": frame(helper, wide_program(
            record("t", 0), record("b", 0, 4), call(1), record("r", 2), zero,
        )),
        "call cannot use a loop marker as an argument": frame(unary, wide_program(
            record("t", 1), record("w", 5), call(first=1), record("x", 0, 5), record("e", 1), zero,
        )),
        "invalid branch wrapping call": frame(helper, wide_program(
            record("t", 1), record("b", 0, 4), call(), zero, zero,
        )),
    }
    for name, data in cases.items():
        try:
            kernel(artifact, data, status=1)
        except AssertionError as error:
            raise AssertionError(name) from error


def main():
    executable = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        try:
            with server(executable, work / "state") as client:
                for dependency in ("builtin", "syscalls", "darwin_io", "stdlib"):
                    client.call("import_package", {"path": str(PACKAGES / dependency)})
                snapshot = client.call("import_package", {"path": str(historical_package(COMPILER))})
                artifact = client.call("build_package", {
                    "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                })["artifact"]
                check_calls(artifact, work)
                check_rejections(artifact)
                check_llmlang_reference(client, work)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_lsc_e2e: passed")


if __name__ == "__main__":
    main()
