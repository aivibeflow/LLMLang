"""Publish canonical SPG inputs and exercise the LS1 bridge CLI."""

from pathlib import Path
import subprocess
import sys
import tempfile

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_scalar_e2e import COMPILER, PACKAGES, run_rust
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


INTERFACE = "scalar_bridge_fixture.compute"


def publish(client, version, integer):
    workspace = client.call("create_package", {
        "name": "scalar_bridge_fixture", "language_version": "2.5.8.1.1",
    })
    suffix = integer.lower()
    applied = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], version, [
            {"op": "set_version", "version": version, "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {
                "op": "put_function", "id": "compute",
                "signature": f"(left: {integer}, right: {integer}) -> Option<{integer}>",
                "canonical_body": (
                    f"{{ return try_arithmetic((left + 1_{suffix}) * (right - -2_{suffix})); }}"
                ),
                "provided_contract": local("plain"),
            },
            {"op": "put_interface", "id": "api", "name": INTERFACE,
             "public_contract": local("plain")},
            {"op": "bind", "interface": local("api"), "implementation": local("compute"),
             "expected_implementation": None},
        ],
    ))
    return client.call("commit_workspace", scope(applied))["package_path"]


def emit(bridge, kernel, package, interface=INTERFACE):
    return subprocess.run(
        [bridge, kernel, package, interface], capture_output=True, timeout=30,
    )


def check_clean_emission(bridge, work, package):
    for name, command, diagnostic in (
        ("empty", ":", b"LS1 kernel did not emit Rust on stdout"),
        ("whitespace", r"printf '\t\n'", b"LS1 kernel did not emit Rust on stdout"),
        (
            "diagnostic",
            "printf 'pub fn scalar() {}\\n'; printf 'unexpected diagnostic\\n' >&2",
            b"LS1 kernel wrote to stderr on success: unexpected diagnostic",
        ),
    ):
        kernel = work / name
        kernel.write_text(f"#!/bin/sh\ncat > /dev/null\n{command}\nexit 0\n")
        kernel.chmod(0o700)
        result = emit(bridge, kernel, package)
        assert (result.returncode, result.stdout, result.stderr) == (
            1, b"", b"KernelFailed: " + diagnostic + b"\n",
        ), result


def main():
    executable, bridge = (Path(argument).resolve() for argument in sys.argv[1:])
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        try:
            with server(executable, work / "state") as client:
                for dependency in ("builtin", "syscalls", "darwin_io", "stdlib"):
                    client.call("import_package", {"path": str(PACKAGES / dependency)})
                snapshot = client.call("import_package", {"path": str(historical_package(COMPILER))})
                kernel = client.call("build_package", {
                    "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                })["artifact"]
                supported = publish(client, "1", "I32")
                unsupported = publish(client, "2", "I64")

                output = emit(bridge, kernel, supported)
                assert (output.returncode, output.stderr) == (0, b""), output
                assert output.stdout == emit(bridge, kernel, supported).stdout
                assert output.stdout == b"""pub fn scalar(p0: i32, p1: i32) -> Option<i32> {
    let v00: i32 = p0;
    let v01: i32 = 0x00000001_u32 as i32;
    let v02: i32 = v00.checked_add(v01)?;
    let v03: i32 = p1;
    let v04: i32 = 0xfffffffe_u32 as i32;
    let v05: i32 = v03.checked_sub(v04)?;
    let v06: i32 = v02.checked_mul(v05)?;
    Some(v06)
}
""", output
                run_rust(work, output.stdout, b"""
    assert_eq!(scalar(5, 6), Some(48));
    assert_eq!(scalar(-2, 0), Some(-2));
    assert_eq!(scalar(i32::MAX, -2), None);
    assert_eq!(scalar(i32::MAX - 1, 0), None);
    """)

                rejected = emit(bridge, kernel, unsupported)
                assert (rejected.returncode, rejected.stdout) == (1, b""), rejected
                assert rejected.stderr == (
                    b"UnsupportedProfile: LS1 requires zero to two I32 parameters and an Option<I32> result\n"
                ), rejected

                missing = emit(bridge, kernel, supported, "scalar_bridge_fixture.absent")
                assert (missing.returncode, missing.stdout) == (1, b""), missing
                assert missing.stderr.startswith(b"MissingInterface: "), missing
                check_clean_emission(bridge, work, supported)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_bridge_e2e: passed")


if __name__ == "__main__":
    main()
