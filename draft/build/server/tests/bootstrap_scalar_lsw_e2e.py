"""Exercise the 1,285-byte LSW profile through the MCP-built kernel."""

from pathlib import Path
import sys
import tempfile

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_scalar_e2e import COMPILER, PACKAGES, kernel, run_rust
from bootstrap_scalar_lsb_e2e import write
from bootstrap_scalar_lsx_e2e import constant, program, record
from mcp_e2e import server, shutdown_suite_daemons


CAPACITY = 1285


def wide_program(*records, arity=0):
    return program(*records, arity=arity, version=b"LSW")


def array(capacity):
    return b"A" + capacity.to_bytes(2, "big") + b"\x00\x00"


def advance(array_index, cursor, count):
    return bytes((ord("d"), array_index, cursor, count, 0))


def check_full_buffer(artifact, work):
    # The last loop write is at capacity - 1. The checked advance after that
    # write reaches the one-past-end cursor used by the kernel's input loop.
    fill = wide_program(
        array(CAPACITY), constant(0), constant(1), record("l", 0), record("m", 1),
        record("w", 13), record("=", 4, 3), record("x", 6, 13),
        record("u", 225), write(0, 4, 8), advance(0, 4, 2), record("s", 4, 10),
        record("e", 5), constant(CAPACITY - 1), record("R", 0, 13), record("k", 14),
    )
    rust = kernel(artifact, fill)
    assert rust == kernel(artifact, fill)
    assert b"let mut v00 = [0_u8; 0x505];" in rust
    assert b"let v03: i32 = v00.len() as i32;" in rust
    assert b"let next = v04.checked_add(v02)?;" in rust
    assert b"if next > v00.len() as i32 { return None; }" in rust
    assert all(allocation not in rust for allocation in (b"Vec", b"Box", b"alloc::"))
    run_rust(work, rust, b"assert_eq!(scalar(), Some(225));")


def check_bounds(artifact, work):
    # Write and read have independent bounds checks. A write to the first
    # byte cannot change the last byte's zero initialization.
    write_then_read = wide_program(
        record("p"), array(CAPACITY), record("u", 255), write(1, 0, 2),
        constant(CAPACITY - 1), record("R", 1, 4), record("k", 5),
        arity=1,
    )
    run_rust(work, kernel(artifact, write_then_read), b"""
    assert_eq!(scalar(0), Some(0));
    assert_eq!(scalar(1284), Some(255));
    assert_eq!(scalar(1285), None);
    assert_eq!(scalar(i32::MAX), None);
    assert_eq!(scalar(-1), None);
    """)

    read = wide_program(
        record("p"), array(CAPACITY), constant(CAPACITY - 1),
        record("u", 255), write(1, 2, 3), record("R", 1, 0), record("k", 5),
        arity=1,
    )
    run_rust(work, kernel(artifact, read), b"""
    assert_eq!(scalar(1283), Some(0));
    assert_eq!(scalar(1284), Some(255));
    assert_eq!(scalar(1285), None);
    assert_eq!(scalar(i32::MIN), None);
    """)

    cursor = wide_program(
        record("p", 0), record("p", 1), array(CAPACITY), constant(0),
        record("u", 0), write(2, 3, 4), advance(2, 0, 1),
        arity=2,
    )
    run_rust(work, kernel(artifact, cursor), b"""
    assert_eq!(scalar(0, 1285), Some(1285));
    assert_eq!(scalar(1284, 1), Some(1285));
    assert_eq!(scalar(1285, 0), Some(1285));
    assert_eq!(scalar(1285, 1), None);
    assert_eq!(scalar(1286, 0), None);
    assert_eq!(scalar(i32::MAX, 1), None);
    assert_eq!(scalar(-1, 1), None);
    assert_eq!(scalar(1, -1), None);
    """)


def check_rejections(artifact):
    zero = constant(0)
    buffer = array(CAPACITY)
    cases = {
        "wide declaration in LSB": program(buffer, zero, version=b"LSB"),
        "wide operation in LSB": program(record("a", 0), record("l", 0), version=b"LSB"),
        "zero capacity": wide_program(array(0), zero),
        "capacity above 1285": wide_program(array(CAPACITY + 1), zero),
        "largest encoded capacity": wide_program(array(65535), zero),
        "noncanonical capacity padding": wide_program(b"A\x05\x05\x00\x01", zero),
        "length of scalar": wide_program(zero, record("l", 0)),
        "array after length query": wide_program(record("l", 1), buffer, zero),
        "cursor update on scalar": wide_program(zero, advance(0, 0, 0)),
        "non-I32 cursor": wide_program(buffer, record("t", 1), zero, advance(0, 1, 2)),
        "non-I32 count": wide_program(buffer, zero, record("u", 1), advance(0, 1, 2)),
        "noncanonical cursor padding": wide_program(buffer, zero, b"d\x00\x01\x01\x01"),
        "count before declaration": wide_program(buffer, zero, advance(0, 1, 3), zero),
        "declared array used as a value": wide_program(zero, buffer),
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
                check_full_buffer(artifact, work)
                check_bounds(artifact, work)
                check_rejections(artifact)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_lsw_e2e: passed")


if __name__ == "__main__":
    main()
