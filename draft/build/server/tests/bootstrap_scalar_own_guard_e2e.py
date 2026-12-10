"""Round-trip the scalar kernel's stored capacity check through the LSX emitter."""

import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans, observe
from bootstrap_scalar_e2e import PACKAGES, kernel
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


SIGNATURE = "(length: I32, capacity: I32) -> I32"
INTERFACE = "scalar_own_guard_fixture.capacity"


def rows(client, snapshot, table):
    return client.call("inspect_spg", {"snapshot_id": snapshot, "table": table})["tables"][table]


def publish_exact_slice(
    client, kernel_snapshot, *, signature_text=SIGNATURE, interface=INTERFACE, validator_uses=2,
):
    signatures = rows(client, kernel_snapshot, "function_signatures")
    signature, = (row for row in signatures.values() if row["functionSignatureContent"] == signature_text)
    functions = rows(client, kernel_snapshot, "functions")
    source, = (
        row for row in functions.values()
        if row["functionSignatureHash"] == signature["functionSignatureHash"]
    )
    implementation = source["implHash"]
    # Keep the source tied to the actual compiler path, not an unused fixture.
    validator_signature, = (
        row["functionSignatureHash"] for row in signatures.values()
        if row["functionSignatureContent"] == "(input: ByteSlice, callee_arity: U8) -> Bool"
    )
    validator, = (
        row for row in functions.values() if row["functionSignatureHash"] == validator_signature
    )
    assert validator["canonicalBody"].count(implementation) == validator_uses, validator

    workspace = client.call("create_package", {
        "name": interface.split(".", 1)[0], "language_version": "2.5.8.1.1",
    })
    applied = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "own-capacity", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {
                "op": "put_function", "id": "fragment", "signature": signature["functionSignatureContent"],
                "canonical_body": source["canonicalBody"], "provided_contract": local("plain"),
            },
            {"op": "put_interface", "id": "api", "name": interface, "public_contract": local("plain")},
            {"op": "bind", "interface": local("api"), "implementation": local("fragment"),
             "expected_implementation": None},
        ],
    ))
    assert applied["identities"]["fragment"] == implementation, applied
    assert applied["identities"]["plain"] == source["providedContractHash"], applied
    published = client.call("commit_workspace", scope(applied))
    snapshot = published["snapshot_id"]
    assert rows(client, snapshot, "functions") == {implementation: source}
    assert rows(client, snapshot, "function_signatures") == {signature["functionSignatureHash"]: signature}
    pins = (implementation, source["providedContractHash"], signature["functionSignatureHash"])
    return published, pins


def project(artifact, pins, data, *, status=0):
    result = subprocess.run(
        [artifact, "project-guard", *pins], input=data, capture_output=True, timeout=10,
    )
    assert (result.returncode, result.stderr) == (status, b""), result
    if status != 0:
        assert result.stdout == b"", result
    return result.stdout


def compare_reference(work, rust, native):
    symbol = native["exports"][INTERFACE]
    source = work / "capacity.rs"
    source.write_bytes(rust + f"""
fn main() {{
    let values = [i32::MIN, -1, 0, 8, 9, 1283, 1284, 1285, i32::MAX];
    for length in values {{
        for capacity in values {{
            let reference = llmlang_native::{symbol}(length, capacity).ok();
            assert_eq!(scalar(length, capacity), reference);
            assert_eq!(reference, Some(i32::from(length <= capacity)));
        }}
    }}
}}
""".encode())
    executable = work / "capacity"
    for flags in ([], ["-O"]):
        subprocess.run([
            os.environ.get("RUSTC", "rustc"), "--edition=2021", *flags,
            "--extern", f"llmlang_native={native['artifact']}",
            str(source), "-o", str(executable),
        ], check=True, timeout=30)
        subprocess.run([executable], check=True, timeout=10)


def check_rejections(artifact, pins, functions, signatures):
    data = functions + signatures
    fields = field_spans(data)
    assert len(fields) == 8
    for index in range(3):
        changed = list(pins)
        changed[index] = corrupt_hash(pins[index].encode(), 0).decode()
        project(artifact, changed, data, status=1)

    for field in (0, 2, 3, 6):
        project(artifact, pins, corrupt_hash(data, fields[field].start), status=1)

    body = fields[1]
    source = data[body]
    unsupported = source.replace(b"<", b">")
    assert unsupported != source
    project(artifact, pins, data[:body.start] + unsupported + data[body.stop:], status=1)
    project(artifact, pins, functions + functions + signatures, status=1)
    project(artifact, pins, data + signatures, status=1)
    project(artifact, pins, data[:-1], status=1)


def main():
    executable, reader_checkout = (Path(argument).resolve() for argument in sys.argv[1:])
    reader_package = reader_checkout / "draft/packages/bootstrap_spg_framing"
    reader_test = reader_checkout / "draft/build/server/tests/bootstrap_spg_framing_e2e.py"
    make_observer = runpy.run_path(str(reader_test))["make_byte_observer"]

    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        try:
            with server(executable, work / "state") as client:
                for dependency in ("builtin", "syscalls", "darwin_io", "stdlib"):
                    client.call("import_package", {"path": str(PACKAGES / dependency)})
                reader_snapshot = client.call("import_package", {"path": str(reader_package)})
                observer = make_observer(client, reader_snapshot)
                imported = client.call("import_package", {"path": str(PACKAGES / "bootstrap_scalar")})
                kernel_snapshot = imported["snapshot_id"]
                artifact = client.call("build_package", {
                    "snapshot_id": kernel_snapshot, "target": "linux-x86_64",
                })["artifact"]
                replay, pins = publish_exact_slice(client, kernel_snapshot)
                reference = client.call("build_package", {
                    "snapshot_id": replay["snapshot_id"], "target": "linux-x86_64",
                })
                package = Path(replay["package_path"])
                functions = observe(observer, package, "functions")
                signatures = observe(observer, package, "function_signatures")
                # The positive compiler path transports the exact reader bytes.
                data = functions + signatures
                frame = project(artifact, pins, data)
                assert frame.startswith(b"LSX")
                assert frame == project(artifact, pins, data)
                rust = kernel(artifact, frame)
                assert b"let v02: bool = v01 < v00;" in rust, rust
                compare_reference(work, rust, reference)
                check_rejections(artifact, pins, functions, signatures)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_own_guard_e2e: passed")


if __name__ == "__main__":
    main()
