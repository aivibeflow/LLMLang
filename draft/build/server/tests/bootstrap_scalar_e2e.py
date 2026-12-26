"""Import the current compiler and verify its native framed emitter."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from bootstrap_spg_framing_e2e import historical_package
from mcp_e2e import server, shutdown_suite_daemons


PACKAGES = Path(__file__).resolve().parents[3] / "packages"
COMPILER = "bootstrap_rust_compiller"
COMPILER_METADATA = json.loads((historical_package(COMPILER) / "package.json").read_text())
COMPILER_SNAPSHOT = COMPILER_METADATA["snapshot_id"]
COMPILER_CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
COMPILER_BINDINGS = {
    f"{COMPILER}.main": "217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac",
    f"{COMPILER}.run_frame": "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45",
}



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


def check_compiler_import(client):
    snapshot = client.call("import_package", {"path": str(historical_package(COMPILER))})
    assert snapshot["snapshot_id"] == COMPILER_SNAPSHOT, snapshot
    assert snapshot["verification_status"] == "unchecked", snapshot
    observed = client.call("inspect_spg", {"snapshot_id": COMPILER_SNAPSHOT})
    assert (observed["name"], observed["version"]) == (COMPILER, COMPILER_METADATA["selection"]["version"])
    tables = observed["tables"]
    interfaces = tables["interfaces"]
    assert {row["name"] for row in interfaces.values()} == COMPILER_BINDINGS.keys()
    version, = tables["versions"]
    bindings = {
        interfaces[row["interfaceHash"]]["name"]: row["implHash"]
        for row in tables["bindings"].values()
        if (row["versionHash"], row["arch"], row["os"]) == (version, "x86_64", "linux")
    }
    assert bindings == COMPILER_BINDINGS, bindings
    assert all(row["publicContractHash"] == COMPILER_CONTRACT for row in interfaces.values())
    main = tables["functions"][COMPILER_BINDINGS[f"{COMPILER}.main"]]["canonicalBody"]
    assert f"{COMPILER}::run_frame()" in main
    assert "bootstrap_scalar::run_frame()" not in main


def main():
    executable = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        try:
            with server(executable, work / "state") as client:
                for dependency in ("builtin", "syscalls", "darwin_io", "stdlib"):
                    client.call("import_package", {"path": str(PACKAGES / dependency)})
                check_compiler_import(client)
                for optimize in (False, True):
                    built = client.call("build_package", {
                        "snapshot_id": COMPILER_SNAPSHOT, "target": "linux-x86_64", "optimize": optimize,
                    })
                    run_frame = f"{COMPILER}.run_frame"
                    assert built["exports"] == {run_frame: f"llmlang_source_{COMPILER_BINDINGS[run_frame]}"}
                    check_emitter(built["artifact"], work)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_e2e: passed")


if __name__ == "__main__":
    main()
