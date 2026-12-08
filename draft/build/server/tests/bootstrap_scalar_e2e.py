"""Build the canonical LLMLang scalar kernel and check its emitted Rust."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile

from mcp_e2e import server, shutdown_suite_daemons


PACKAGES = Path(__file__).resolve().parents[3] / "packages"


def kernel(artifact, input_bytes, *, status=0):
    result = subprocess.run(
        [artifact], input=input_bytes, capture_output=True, timeout=10,
    )
    assert (result.returncode, result.stderr) == (status, b""), result
    if status != 0:
        assert result.stdout == b"", result
    return result.stdout


def run_rust(work, source, assertions):
    path = work / "emitted.rs"
    path.write_bytes(source + b"fn main() {\n" + assertions + b"\n}\n")
    executable = work / "emitted"
    for flags in ([], ["-O"]):
        subprocess.run([
            os.environ.get("RUSTC", "rustc"), "--edition=2021", *flags,
            str(path), "-o", str(executable),
        ], check=True, timeout=30)
        subprocess.run([executable], check=True, timeout=10)


def check_emitter(artifact, work):
    parameter = b"p\x00\x00\x00\x00"
    second_parameter = b"p\x01\x00\x00\x00"
    constant = b"c\xff\xff\xff\xfe"
    multiply = b"*\x00\x02\x00\x00"
    subtract = b"-\x03\x01\x00\x00"
    add = b"+\x03\x04\x00\x00"
    program = b"LS1\x02" + parameter + second_parameter + constant + multiply + subtract + add
    rust = kernel(artifact, program)
    assert rust == kernel(artifact, program)
    assert rust == b"""pub fn scalar(p0: i32, p1: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = p1;
    let v02: i32 = 0xfffffffe_u32 as i32;
    let v03: i32 = v00.checked_mul(v02)?;
    let v04: i32 = v03.checked_sub(v01)?;
    let v05: i32 = v03.checked_add(v04)?;
    Some(v05)
}
""", rust
    run_rust(work, rust, b"""
    assert_eq!(scalar(11, 3), Some(-47));
    assert_eq!(scalar(-2, 3), Some(5));
    assert_eq!(scalar(i32::MIN, 0), None);
    assert_eq!(scalar(1, i32::MAX), None);
    assert_eq!(scalar(1_000_000_000, 0), None);
    """)

    rust = kernel(artifact, b"LS1\x00c\x80\x00\x00\x00")
    run_rust(work, rust, b"assert_eq!(scalar(), Some(i32::MIN));")

    # Exercise the full record range, including a reference to index 254.
    step = b"+\x00\x00\x00\x00"
    chain = b"".join(bytes((ord("+"), previous, 0, 0, 0)) for previous in range(255))
    boundary = b"LS1\x01" + parameter + chain
    rust = kernel(artifact, boundary)
    assert b"let vff: i32 = vfe.checked_add(v00)?;\n    Some(vff)\n" in rust
    run_rust(work, rust, b"assert_eq!(scalar(7), Some(1792));")

    for invalid in (
        b"",
        b"LS1\x00",
        b"LS2\x00" + constant,
        b"LS1\x03" + constant,
        b"LS1\x00" + constant[:-1],
        b"LS1\x00" + constant + b"\n",
        b"LS1\x00" + parameter,
        b"LS1\x01" + second_parameter,
        b"LS1\x01p\x00\x01\x00\x00",
        b"LS1\x00" + step,
        b"LS1\x00" + constant + b"+\x00\x02\x00\x00",
        b"LS1\x00" + constant + b"+\x00\x00\x00\x01",
        b"LS1\x00" + constant + b"/\x00\x00\x00\x00",
        boundary + constant,
    ):
        kernel(artifact, invalid, status=1)


def main():
    executable = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        try:
            with server(executable, work / "state") as client:
                for dependency in ("builtin", "syscalls", "stdlib"):
                    client.call("import_package", {"path": str(PACKAGES / dependency)})
                snapshot = client.call("import_package", {"path": str(PACKAGES / "bootstrap_scalar")})
                assert snapshot["verification_status"] == "unchecked", snapshot
                artifact = client.call("build_package", {
                    "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                })["artifact"]
                check_emitter(artifact, work)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_e2e: passed")


if __name__ == "__main__":
    main()
