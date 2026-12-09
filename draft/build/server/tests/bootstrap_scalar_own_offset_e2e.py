"""Round-trip the scalar kernel's stored record offset through the LSX emitter."""

import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans, observe
from bootstrap_scalar_e2e import PACKAGES, kernel
from bootstrap_scalar_own_guard_e2e import project, publish_exact_slice
from mcp_e2e import server, shutdown_suite_daemons


SIGNATURE = "(index: I32) -> I32"
INTERFACE = "scalar_own_offset_fixture.offset"


def compare_reference(work, rust, native):
    symbol = native["exports"][INTERFACE]
    source = work / "record_offset.rs"
    source.write_bytes(rust + f"""
fn main() {{
    for index in 0..=255 {{
        let reference = llmlang_native::{symbol}(index).ok();
        assert_eq!(scalar(index), reference);
        assert_eq!(reference, Some(4 + index * 5));
    }}
    for index in [i32::MIN, -256, -1, 256, 257, i32::MAX] {{
        let reference = llmlang_native::{symbol}(index).ok();
        assert_eq!(scalar(index), reference);
        assert_eq!(reference, Some(-1));
    }}
}}
""".encode())
    executable = work / "record_offset"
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
    for old, replacement in ((b"*", b"/"), (b"255_i32", b"2147483648_i32"),
                             (b"255_i32", b"25 _i32")):
        changed = source.replace(old, replacement)
        assert changed != source, source
        length = len(changed).to_bytes(4, "little")
        project(artifact, pins, data[:body.start - 4] + length + changed + data[body.stop:], status=1)
    project(artifact, pins, functions + functions + signatures, status=1)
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
                replay, pins = publish_exact_slice(
                    client, kernel_snapshot, signature_text=SIGNATURE, interface=INTERFACE, validator_uses=1,
                )
                reference = client.call("build_package", {
                    "snapshot_id": replay["snapshot_id"], "target": "linux-x86_64",
                })
                package = Path(replay["package_path"])
                functions = observe(observer, package, "functions")
                signatures = observe(observer, package, "function_signatures")
                data = functions + signatures
                frame = project(artifact, pins, data)
                assert frame.startswith(b"LSX")
                assert frame == project(artifact, pins, data)
                rust = kernel(artifact, frame)
                assert rust.count(b"return Some(") == 2, rust
                assert b"checked_mul" in rust and b"checked_add" in rust, rust
                compare_reference(work, rust, reference)
                check_rejections(artifact, pins, functions, signatures)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_own_offset_e2e: passed")


if __name__ == "__main__":
    main()
