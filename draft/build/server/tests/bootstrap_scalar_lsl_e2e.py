"""Exercise LSL mutable locals and loop targets through the MCP-built kernel."""

from pathlib import Path
import sys
import tempfile

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_scalar_e2e import COMPILER, PACKAGES, kernel, run_rust
from bootstrap_scalar_lsx_e2e import constant, program, record
from mcp_e2e import server, shutdown_suite_daemons


def loop_program(*records, arity=0):
    return program(*records, arity=arity, version=b"LSL")


def check_loops(artifact, work):
    countdown = loop_program(
        record("p"), constant(0), constant(1), record("m", 0), record("m", 1),
        record("w", 13),
        record("<", 3, 2), record("x", 6, 13),
        record("+", 4, 3), record("s", 4, 8),
        record("-", 3, 2), record("s", 3, 10),
        record("e", 5), record("i", 4),
        arity=1,
    )
    rust = kernel(artifact, countdown)
    assert rust == kernel(artifact, countdown)
    assert rust == b"""pub fn scalar(p0: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = 0x00000000_u32 as i32;
    let v02: i32 = 0x00000001_u32 as i32;
    let mut v03: i32 = v00;
    let mut v04: i32 = v01;
    loop {
        let v06: bool = v03 < v02;
        if v06 { break; }
        let v08: i32 = v04.checked_add(v03)?;
        v04 = v08;
        let v0a: i32 = v03.checked_sub(v02)?;
        v03 = v0a;
    }
    let v0d: i32 = v04;
    Some(v0d)
}
""", rust
    run_rust(work, rust, b"""
    assert_eq!(scalar(-4), Some(0));
    assert_eq!(scalar(0), Some(0));
    assert_eq!(scalar(1), Some(1));
    assert_eq!(scalar(5), Some(15));
    assert_eq!(scalar(i32::MAX), None);
    """)

    # A Bool write survives the backedge and changes the next break condition.
    # The second exit takes the same target and skips the backedge entirely.
    once = loop_program(
        record("p"), constant(0), constant(1), record("t", 0), record("t", 1),
        record("n", 3), record("m", 0), record("w", 16),
        record("x", 5, 16), record("+", 6, 2), record("s", 6, 9),
        record("s", 5, 4), record("=", 0, 1), record("x", 12, 16),
        record("s", 6, 0), record("e", 7), record("i", 6),
        arity=1,
    )
    run_rust(work, kernel(artifact, once), b"""
    assert_eq!(scalar(0), Some(1));
    assert_eq!(scalar(30), Some(30));
    assert_eq!(scalar(i32::MAX), None);
    """)

    # A taken break must bypass the overflow that immediately follows it.
    for guard, result in ((0, b"None"), (1, b"Some(i32::MAX)")):
        rust = kernel(artifact, loop_program(
            record("t", guard), constant(2**31 - 1), constant(1), record("m", 1),
            record("w", 9), record("x", 0, 9), record("+", 1, 2),
            record("s", 3, 6), record("e", 4), record("i", 3),
        ))
        run_rust(work, rust, b"assert_eq!(scalar(), " + result + b");")


def check_rejections(artifact):
    one = constant(1)
    flag = record("t", 1)
    close = record("e", 2)
    loop = record("w", 5)
    leave = record("x", 1, 5)
    cases = {
        "new instruction in LSX": program(one, record("m", 0)),
        "forward initializer": loop_program(record("m", 1), one),
        "wrong initializer type": loop_program(flag, record("m", 0), one),
        "assignment to immutable": loop_program(one, record("s", 0, 0), one),
        "assignment type mismatch": loop_program(one, flag, record("m", 0), record("s", 2, 1), one),
        "assignment from a forward local": loop_program(one, record("m", 0), record("s", 1, 3), one),
        "noncanonical assignment padding": loop_program(one, record("m", 0), b"s\x01\x00\x01\x00", one),
        "exit outside loop": loop_program(one, flag, leave, one),
        "close outside loop": loop_program(one, flag, close, one),
        "non-Bool exit": loop_program(one, flag, loop, record("x", 0, 5), close, one),
        "missing exit": loop_program(one, flag, loop, one, close, one),
        "missing exit in second loop": loop_program(
            one, flag, loop, leave, close, record("w", 8), one, record("e", 5), one,
        ),
        "exit to a different block": loop_program(one, flag, loop, record("x", 1, 4), close, one),
        "missing fallthrough": loop_program(one, flag, loop, leave, close),
        "invalid backedge": loop_program(one, flag, loop, leave, record("e", 1), one),
        "invalid loop closer": loop_program(one, flag, loop, leave, one, one),
        "nested loops": loop_program(
            one, flag, record("w", 8), record("w", 6), record("x", 1, 6),
            record("e", 3), record("x", 1, 8), close, one,
        ),
        "mutable declaration inside loop": loop_program(
            one, flag, record("w", 6), record("m", 0), record("x", 1, 6), close, one,
        ),
        "read loop local after break": loop_program(
            one, flag, record("w", 6), one, record("x", 1, 6), close, record("i", 3),
        ),
        "read loop local after zero-iteration exit": loop_program(
            one, flag, record("w", 6), record("x", 1, 6), one, close, record("i", 4),
        ),
        "assignment from a closed loop": loop_program(
            one, flag, record("m", 0), record("w", 7), one,
            record("x", 1, 7), record("e", 3), record("s", 2, 4), one,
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
                check_loops(artifact, work)
                check_rejections(artifact)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_lsl_e2e: passed")


if __name__ == "__main__":
    main()
