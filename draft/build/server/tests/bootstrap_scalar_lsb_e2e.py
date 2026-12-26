"""Exercise LSB byte arrays and bounds checks through the MCP-built kernel."""

from pathlib import Path
import sys
import tempfile

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_scalar_e2e import COMPILER, PACKAGES, kernel, run_rust
from bootstrap_scalar_lsx_e2e import constant, program, record
from mcp_e2e import server, shutdown_suite_daemons


def storage_program(*records, arity=0):
    return program(*records, arity=arity, version=b"LSB")


def write(array, index, value):
    return bytes((ord("W"), array, index, value, 0))


def check_storage(artifact, work):
    # Reading an untouched byte returns zero. Writing changes the addressed
    # byte and leaves both the checked conversions and I32 result explicit.
    transfer = storage_program(
        record("p", 0), record("p", 1), record("a", 3), record("R", 2, 0),
        record("k", 3), record("j", 1), write(2, 0, 5), record("R", 2, 0),
        record("k", 7), record("+", 4, 8),
        arity=2,
    )
    rust = kernel(artifact, transfer)
    assert rust == kernel(artifact, transfer)
    assert rust == b"""pub fn scalar(p0: i32, p1: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = p1;
    let mut v02 = [0_u8; 0x004];
    let v03: u8 = *v02.get(usize::try_from(v00).ok()?)?;
    let v04: i32 = i32::from(v03);
    let v05: u8 = u8::try_from(v01).ok()?;
    *v02.get_mut(usize::try_from(v00).ok()?)? = v05;
    let v07: u8 = *v02.get(usize::try_from(v00).ok()?)?;
    let v08: i32 = i32::from(v07);
    let v09: i32 = v04.checked_add(v08)?;
    Some(v09)
}
""", rust
    run_rust(work, rust, b"""
    assert_eq!(scalar(0, 255), Some(255));
    assert_eq!(scalar(3, 42), Some(42));
    assert_eq!(scalar(4, 42), None);
    assert_eq!(scalar(-1, 42), None);
    assert_eq!(scalar(i32::MIN, 42), None);
    assert_eq!(scalar(0, 256), None);
    assert_eq!(scalar(0, -1), None);
    """)

    # An invalid write must fail before the fixed, in-bounds read. Writing
    # index zero must leave the last byte initialized to zero.
    boundary = storage_program(
        record("p"), record("a", 255), record("u", 255), write(1, 0, 2),
        constant(255), record("R", 1, 4), record("k", 5),
        arity=1,
    )
    run_rust(work, kernel(artifact, boundary), b"""
    assert_eq!(scalar(0), Some(0));
    assert_eq!(scalar(255), Some(255));
    assert_eq!(scalar(256), None);
    assert_eq!(scalar(-1), None);
    """)

    # A root array persists across loop iterations while local U8 values are
    # recreated per iteration. The last loop write remains visible on exit.
    fill = storage_program(
        record("a", 3), constant(0), constant(1), constant(4), record("m", 1),
        record("w", 13), record("=", 4, 3), record("x", 6, 13),
        record("j", 4), write(0, 4, 8), record("+", 4, 2), record("s", 4, 10),
        record("e", 5), constant(3), record("R", 0, 13), record("k", 14),
    )
    run_rust(work, kernel(artifact, fill), b"assert_eq!(scalar(), Some(3));")

    # A skipped guard must not run its otherwise out-of-bounds read.
    for condition, result in ((0, b"Some(42)"), (1, b"None")):
        guarded = storage_program(
            constant(0), constant(1), record("a", 0), record("u", 7),
            write(2, 0, 3), record("t", condition), record("b", 5, 10),
            record("R", 2, 1), record("k", 7), record("r", 8), constant(42),
        )
        run_rust(work, kernel(artifact, guarded), b"assert_eq!(scalar(), " + result + b");")

    overflow = storage_program(constant(2**31 - 1), constant(1), record("+", 0, 1))
    run_rust(work, kernel(artifact, overflow), b"assert_eq!(scalar(), None);")


def check_rejections(artifact):
    one = constant(1)
    array = record("a", 1)
    byte = record("u", 1)
    cases = {
        "byte instruction in LSL": program(array, one, version=b"LSL"),
        "noncanonical array padding": storage_program(record("a", 1, 1), one),
        "noncanonical literal padding": storage_program(record("u", 1, 1), one),
        "read from scalar": storage_program(one, record("R", 0, 0), one),
        "read before declaration": storage_program(one, record("R", 2, 0), array, one),
        "U8 index": storage_program(array, byte, record("R", 0, 1), one),
        "Bool index": storage_program(array, record("t", 1), record("R", 0, 1), one),
        "write to scalar": storage_program(one, byte, write(0, 0, 1), one),
        "write from I32": storage_program(array, one, write(0, 1, 1), one),
        "write from forward local": storage_program(array, one, write(0, 1, 3), byte, one),
        "noncanonical write padding": storage_program(array, one, byte, b"W\x00\x01\x02\x01", one),
        "Bool conversion to byte": storage_program(record("t", 1), record("j", 0), one),
        "array conversion to I32": storage_program(array, record("k", 0)),
        "U8 arithmetic": storage_program(byte, record("+", 0, 0), one),
        "U8 result": storage_program(one, byte),
        "array result": storage_program(one, array),
        "buffer declaration inside loop": storage_program(
            one, record("t", 1), record("w", 6), array, record("x", 1, 6),
            record("e", 2), one,
        ),
        "write from closed-loop local": storage_program(
            array, one, record("t", 1), record("w", 7), byte, record("x", 2, 7),
            record("e", 3), write(0, 1, 4), one,
        ),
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
                check_storage(artifact, work)
                check_rejections(artifact)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_lsb_e2e: passed")


if __name__ == "__main__":
    main()
