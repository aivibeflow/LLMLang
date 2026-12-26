"""Pipe indexed reader output for the existing SPG fixture through LLMLang."""

from pathlib import Path
import re
import runpy
import struct
import subprocess
import sys
import tempfile

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_scalar_e2e import COMPILER, PACKAGES, kernel, run_rust
from bootstrap_scalar_lsc_e2e import EXAMPLES, publish_llmlang_reference
from mcp_e2e import server, shutdown_suite_daemons


def observe(observer, package, table):
    with (package / f"{table}.dump").open("rb") as dump:
        result = subprocess.run(
            [observer, table, package / f"{table}.index.json"],
            stdin=dump, capture_output=True, timeout=30,
        )
    assert (result.returncode, result.stderr) == (0, b""), result
    return result.stdout


def project(artifact, data, *, status=0):
    result = subprocess.run(
        [artifact, "project-call"], input=data, capture_output=True, timeout=10,
    )
    assert (result.returncode, result.stderr) == (status, b""), result
    if status != 0:
        assert result.stdout == b"", result
    return result.stdout


def field_spans(data):
    """Locate fields for negative test mutations only."""
    spans = []
    pos = 0
    while pos < len(data):
        count, = struct.unpack_from("<I", data, pos)
        start = pos + 4
        pos = start + count
        assert pos <= len(data)
        spans.append(slice(start, pos))
    return spans


def corrupt_hash(data, offset):
    replacement = b"0" if data[offset] != ord("0") else b"1"
    return data[:offset] + replacement + data[offset + 1:]


def check_rejections(artifact, functions, signatures):
    joined = functions + signatures
    fields = field_spans(joined)
    assert len(fields) == 14, fields
    # Both pins are taken from the fixture's actual canonical body.
    caller, = (field for field in (fields[1], fields[7]) if b"call" in joined[field])
    pins = list(re.finditer(rb'"([0-9a-f]{64})"', joined[caller]))
    assert len(pins) == 2, joined[caller]
    call_hash, contract_hash = (caller.start + match.start(1) for match in pins)
    first = joined[fields[0]]
    second = fields[6]
    signature = fields[13]
    wrong_type = joined[signature].replace(b"I32", b"I64")
    cases = {
        "unknown implementation pin": corrupt_hash(joined, call_hash),
        "wrong required contract": corrupt_hash(joined, contract_hash),
        "unknown signature pin": corrupt_hash(joined, fields[3].start),
        "duplicate implementation identity": joined[:second.start] + first + joined[second.stop:],
        "extra signature row": joined + signatures,
        "unknown signature type": joined[:signature.start] + wrong_type + joined[signature.stop:],
        "truncated signature row": joined[:-1],
        "invalid field length": b"\xff" * 4 + joined[4:],
        "unsupported body operator": joined[:caller.start] + joined[caller].replace(b"+", b"/") + joined[caller.stop:],
    }
    for name, data in cases.items():
        assert data != joined, name
        try:
            project(artifact, data, status=1)
        except AssertionError as error:
            raise AssertionError(name) from error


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
                kernel_snapshot = client.call("import_package", {"path": str(historical_package(COMPILER))})
                artifact = client.call("build_package", {
                    "snapshot_id": kernel_snapshot["snapshot_id"], "target": "linux-x86_64",
                })["artifact"]
                source = publish_llmlang_reference(client)
                package = Path(source["package_path"])
                functions = observe(observer, package, "functions")
                signatures = observe(observer, package, "function_signatures")
                # Positive transport preserves the reader's exact field bytes.
                data = functions + signatures
                frame = project(artifact, data)
                assert frame.startswith(b"LSC")
                assert frame == project(artifact, data)
                rust = kernel(artifact, frame)
                assert b"fn helper(p0: i32, p1: i32)" in rust
                assert b"helper(v01, v00)?" in rust
                run_rust(work, rust, EXAMPLES)
                check_rejections(artifact, functions, signatures)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_call_projection_e2e: passed")


if __name__ == "__main__":
    main()
