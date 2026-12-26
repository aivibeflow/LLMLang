"""Round-trip the validator's stored opcode read through the LSR emitter."""

import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans, observe
from bootstrap_scalar_e2e import COMPILER, PACKAGES, kernel
from bootstrap_scalar_lsx_e2e import constant, program, record
from bootstrap_scalar_own_guard_e2e import project, publish_exact_slice
from mcp_e2e import server, shutdown_suite_daemons


SIGNATURE = "(input: ByteSlice, offset: I32) -> I32"
INTERFACE = "scalar_own_read_fixture.opcode"


def compare_reference(work, rust, native):
    symbol = native["exports"][INTERFACE]
    source = work / "opcode.rs"
    source.write_bytes(rust + f"""
fn main() {{
    let mut frame = [0_u8; 1285];
    frame[4] = b'R';
    frame[1279] = 0x80;
    frame[1284] = 0xff;
    let inputs: [&[u8]; 6] = [&[], &[0], &frame[..4], &frame[..5], &frame[..1284], &frame];
    let offsets = [i32::MIN, -1, 0, 3, 4, 5, 1279, 1283, 1284, 1285, i32::MAX];

    for input in inputs {{
        for offset in offsets {{
            let reference = llmlang_native::{symbol}(input, offset);
            assert_eq!(scalar(input, offset), Some(reference));
            let expected = if offset < 0 || offset as usize >= input.len() {{
                -1
            }} else {{
                i32::from(input[offset as usize])
            }};
            assert_eq!(reference, expected);
        }}
    }}
}}
""".encode())
    executable = work / "opcode"
    for flags in ([], ["-O"]):
        subprocess.run([
            os.environ.get("RUSTC", "rustc"), "--edition=2021", *flags,
            "--extern", f"llmlang_native={native['artifact']}",
            str(source), "-o", str(executable),
        ], check=True, timeout=30)
        subprocess.run([executable], check=True, timeout=10)


def guarded_read(*operands):
    return bytes((ord("G"), *operands))


def check_wire_rejections(artifact):
    borrowed, index, fallback = record("p"), record("p", 1), constant(-1)

    def lsr(*records, arity=2):
        return program(*records, arity=arity, version=b"LSR")

    cases = {
        "wrong arity": lsr(borrowed, index, fallback, guarded_read(0, 1, 2, 0), arity=1),
        "slice returned as I32": lsr(borrowed),
        "scalar used as slice": lsr(borrowed, index, fallback, guarded_read(1, 1, 2, 0)),
        "slice used as index": lsr(borrowed, index, fallback, guarded_read(0, 0, 2, 0)),
        "slice used as fallback": lsr(borrowed, index, fallback, guarded_read(0, 1, 0, 0)),
        "forward fallback": lsr(borrowed, index, guarded_read(0, 1, 3, 0), fallback),
        "invalid padding": lsr(borrowed, index, fallback, guarded_read(0, 1, 2, 1)),
        "borrowed read in frozen profile": program(
            borrowed, index, fallback, guarded_read(0, 1, 2, 0), arity=2, version=b"LSW",
        ),
    }
    for name, data in cases.items():
        try:
            kernel(artifact, data, status=1)
        except AssertionError as error:
            raise AssertionError(name) from error


def check_source_rejections(artifact, pins, functions, signatures):
    data = functions + signatures
    fields = field_spans(data)
    assert len(fields) == 8
    for index in range(3):
        changed = list(pins)
        changed[index] = corrupt_hash(pins[index].encode(), 0).decode()
        project(artifact, changed, data, status=1)
    body = fields[1]
    source = data[body]
    for old, replacement in ((b">=", b">"), (b"-1_i32", b"-2_i32"),
                             (b"input[index]", b"input[offset]")):
        changed = source.replace(old, replacement, 1)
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
                imported = client.call("import_package", {"path": str(historical_package(COMPILER))})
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
                assert frame.startswith(b"LSR")
                assert frame == project(artifact, pins, data)
                rust = kernel(artifact, frame)
                assert b"p0: &[u8]" in rust and b".get(index)" in rust, rust
                compare_reference(work, rust, reference)
                check_source_rejections(artifact, pins, functions, signatures)
                check_wire_rejections(artifact)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_own_read_e2e: passed")


if __name__ == "__main__":
    main()
