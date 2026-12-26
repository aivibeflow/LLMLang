"""Exercise LSX typed locals and guards through the MCP-built LLMLang kernel."""

from pathlib import Path
import sys
import tempfile

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_scalar_e2e import COMPILER, PACKAGES, kernel, run_rust
from mcp_e2e import server, shutdown_suite_daemons


def record(opcode, first=0, second=0):
    return bytes((ord(opcode), first, second, 0, 0))


def constant(value):
    return b"c" + value.to_bytes(4, "big", signed=True)


def program(*records, arity=0, version=b"LSX"):
    return version + bytes((arity,)) + b"".join(records)


def check_guards(artifact, work):
    # Negative values are negated. Equal nonnegative inputs return directly.
    # The fallthrough computes the sum only when neither guard returns.
    guarded = program(
        record("p", 0), record("p", 1), constant(0),
        record("<", 0, 2), record("q", 3), record("b", 4, 9),
        constant(-1), record("*", 0, 6), record("r", 7),
        record("=", 0, 1), record("b", 9, 13),
        record("i", 1), record("r", 11),
        record("i", 0), record("+", 13, 1),
        arity=2,
    )
    rust = kernel(artifact, guarded)
    assert rust == kernel(artifact, guarded)
    assert rust == b"""pub fn scalar(p0: i32, p1: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = p1;
    let v02: i32 = 0x00000000_u32 as i32;
    let v03: bool = v00 < v02;
    let v04: bool = v03;
    if v04 {
        let v06: i32 = 0xffffffff_u32 as i32;
        let v07: i32 = v00.checked_mul(v06)?;
        return Some(v07);
    }
    let v09: bool = v00 == v01;
    if v09 {
        let v0b: i32 = v01;
        return Some(v0b);
    }
    let v0d: i32 = v00;
    let v0e: i32 = v0d.checked_add(v01)?;
    Some(v0e)
}
""", rust
    run_rust(work, rust, b"""
    assert_eq!(scalar(-5, 2), Some(5));
    assert_eq!(scalar(i32::MIN, 0), None);
    assert_eq!(scalar(i32::MAX, i32::MAX), Some(i32::MAX));
    assert_eq!(scalar(i32::MAX, 1), None);
    assert_eq!(scalar(5, 6), Some(11));
    """)

    # A record that would overflow is executed only inside the chosen branch.
    for guard, result in ((0, b"Some(1)"), (1, b"None")):
        rust = kernel(artifact, program(
            constant(2**31 - 1), constant(1), record("t", guard),
            record("b", 2, 6), record("+", 0, 1), record("r", 4),
            record("i", 1),
        ))
        run_rust(work, rust, b"assert_eq!(scalar(), " + result + b");")


def check_rejections(artifact):
    one = constant(1)
    flag = record("t", 1)
    close = record("r", 0)
    cases = {
        "LS1 cannot opt into LSX operations": program(flag, one, version=b"LS1"),
        "unsupported format": program(one, version=b"LS2"),
        "invalid Bool literal": program(record("t", 2), one),
        "Bool padding": program(record("t", 1, 1), one),
        "Bool result": program(one, flag),
        "Bool arithmetic operand": program(one, flag, record("+", 1, 0)),
        "Bool comparison operand": program(one, flag, record("<", 1, 0), one),
        "wrong typed copy": program(one, record("q", 0), one),
        "forward operand": program(record("i", 1), one),
        "I32 branch condition": program(one, record("b", 0, 3), close, one),
        "Bool return value": program(one, flag, record("b", 1, 4), record("r", 1), one),
        "unscoped return": program(one, close, one),
        "backward target": program(one, flag, record("b", 1, 1), close, one),
        "missing fallthrough": program(one, flag, record("b", 1, 4), close),
        "missing terminal return": program(one, flag, record("b", 1, 4), one, one),
        "early return inside guard": program(one, flag, record("b", 1, 5), close, one, one),
        "branch-local read after guard": program(
            one, flag, record("b", 1, 5), constant(2), record("r", 3), record("i", 3),
        ),
        "nested guard": program(
            one, flag, record("b", 1, 6), record("b", 1, 5), close, close, one,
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
                check_guards(artifact, work)
                check_rejections(artifact)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_lsx_e2e: passed")


if __name__ == "__main__":
    main()
