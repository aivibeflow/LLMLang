"""Replay the actual frame-span loop and its two exact linked helpers."""

import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans, observe
from bootstrap_scalar_e2e import PACKAGES
from bootstrap_scalar_own_guard_e2e import rows
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


INTERFACE = "scalar_own_frame_fixture.span"
SIGNATURES = {
    "offset": "(index: I32) -> I32",
    "byte": "(input: ByteSlice, offset: I32) -> I32",
    "span": "(input: ByteSlice, count: I32) -> I32",
}


def publish_exact_span(client, kernel_snapshot):
    signatures = rows(client, kernel_snapshot, "function_signatures")
    functions = rows(client, kernel_snapshot, "functions")
    selected = {}
    for name, text in SIGNATURES.items():
        signature, = (row for row in signatures.values() if row["functionSignatureContent"] == text)
        function, = (
            row for row in functions.values() if row["functionSignatureHash"] == signature["functionSignatureHash"]
        )
        selected[name] = function
    validator_signature, = (
        row["functionSignatureHash"] for row in signatures.values()
        if row["functionSignatureContent"] == "(input: ByteSlice, callee_arity: U8) -> Bool"
    )
    validator, = (row for row in functions.values() if row["functionSignatureHash"] == validator_signature)
    assert selected["span"]["implHash"] in validator["canonicalBody"]
    assert selected["span"]["canonicalBody"].count(selected["offset"]["implHash"]) == 1
    assert selected["span"]["canonicalBody"].count(selected["byte"]["implHash"]) == 2

    workspace = client.call("create_package", {
        "name": "scalar_own_frame_fixture", "language_version": "2.5.8.1.1",
    })
    workspace_id = workspace["workspace_id"]
    plain = {"op": "put_contract", "id": "plain", "rules": []}

    def put_function(name):
        return {
            "op": "put_function", "id": name, "signature": SIGNATURES[name],
            "canonical_body": selected[name]["canonicalBody"], "provided_contract": local("plain"),
        }

    helpers = client.call("apply_change_set", apply_request(
        workspace_id, workspace["revision"], "span-helpers", [
            {"op": "set_version", "version": "1", "expected_version": None},
            plain, put_function("offset"), put_function("byte"),
        ],
    ))
    loop = client.call("apply_change_set", apply_request(
        workspace_id, helpers["revision"], "span-loop", [
            plain, put_function("span"),
            {"op": "put_interface", "id": "api", "name": INTERFACE, "public_contract": local("plain")},
            {"op": "bind", "interface": local("api"), "implementation": local("span"),
             "expected_implementation": None},
        ],
    ))
    for result, names in ((helpers, ("offset", "byte")), (loop, ("span",))):
        for name in names:
            assert result["identities"][name] == selected[name]["implHash"], result
            assert result["identities"]["plain"] == selected[name]["providedContractHash"], result
    replay = client.call("commit_workspace", scope(loop))
    snapshot = replay["snapshot_id"]
    assert rows(client, snapshot, "functions") == {row["implHash"]: row for row in selected.values()}
    assert rows(client, snapshot, "function_signatures") == {
        row["functionSignatureHash"]: signatures[row["functionSignatureHash"]] for row in selected.values()
    }
    pins = {
        name: (row["implHash"], row["providedContractHash"], row["functionSignatureHash"])
        for name, row in selected.items()
    }
    return replay, pins


def row_bytes(data, identity, width):
    """Select a whole observed row without changing any of its bytes."""
    fields = field_spans(data)
    assert len(fields) % width == 0
    start, = (
        index for index in range(0, len(fields), width)
        if data[fields[index]] == identity.encode()
    )
    return data[fields[start].start - 4:fields[start + width - 1].stop]


def emit(artifact, mode, pins, data, *, status=0):
    result = subprocess.run(
        [artifact, mode, *pins], input=data, capture_output=True, timeout=10,
    )
    assert (result.returncode, result.stderr) == (status, b""), result
    if status != 0:
        assert result.stdout == b"", result
    return result.stdout


def compare_reference(work, rust, native):
    symbol = native["exports"][INTERFACE]
    path = work / "frame_span.rs"
    path.write_bytes(rust + f"""
fn main() {{
    let mut frame = [0_u8; 1285];
    frame[..4].copy_from_slice(b"LS1\\x00");
    for record in frame[4..].chunks_exact_mut(5) {{
        record[0] = b'c';
    }}
    for length in [0, 3, 4, 8, 9, 10, 13, 14, 15, 18, 19, 20, 1278, 1279, 1283, 1284, 1285] {{
        let input = &frame[..length];
        for count in [i32::MIN, -1, 0, 1, 2, 3, 255, 256, 257, i32::MAX] {{
            let native = llmlang_native::{symbol}(input, count);
            let expected = i32::from((1..=256).contains(&count) && length == 4 + count as usize * 5);
            assert_eq!(native, expected, "{{length}}/{{count}}");
            assert_eq!(scalar(input, count), Some(native), "{{length}}/{{count}}");
        }}
    }}
}}
""".encode())
    executable = work / "frame_span"
    for flags in ([], ["-O"]):
        subprocess.run([
            os.environ.get("RUSTC", "rustc"), "--edition=2021", *flags,
            "--extern", f"llmlang_native={native['artifact']}",
            str(path), "-o", str(executable),
        ], check=True, timeout=30)
        subprocess.run([executable], check=True, timeout=10)


def check_rejections(artifact, selected, span_args, pins):
    # Tamper with each exact selected or linked pin independently.
    for i in range(len(span_args)):
        changed = list(span_args)
        changed[i] = corrupt_hash(changed[i].encode(), 0).decode()
        emit(artifact, "project-frame", changed, selected["span"], status=1)

    data = selected["span"]
    body = field_spans(data)[1]
    source = data[body]
    for old, replacement in ((rb"index\s*<\s*count", b"index <= count"),
                             (rb"index\s*\+=\s*1_i32", b"index += 0_i32"),
                             (rb"end\s*=\s*last\s*\+\s*1_i32", b"end = last + 2_i32")):
        changed = re.sub(old, replacement, source, count=1)
        assert changed != source, source
        mutated = data[:body.start - 4] + len(changed).to_bytes(4, "little") + changed + data[body.stop:]
        emit(artifact, "project-frame", span_args, mutated, status=1)

    emit(artifact, "project-frame", span_args, data[:-1], status=1)
    emit(artifact, "project-frame", span_args, data + data, status=1)
    emit(artifact, "project-helper", pins["span"], data, status=1)
    emit(artifact, "project-frame", pins["offset"] + span_args[3:], selected["offset"], status=1)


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
                replay, pins = publish_exact_span(client, kernel_snapshot)
                reference = client.call("build_package", {
                    "snapshot_id": replay["snapshot_id"], "target": "linux-x86_64",
                })
                package = Path(replay["package_path"])
                functions = observe(observer, package, "functions")
                signatures = observe(observer, package, "function_signatures")
                selected = {
                    name: row_bytes(functions, identities[0], 6) + row_bytes(signatures, identities[2], 2)
                    for name, identities in pins.items()
                }
                offset = emit(artifact, "project-helper", pins["offset"], selected["offset"])
                byte = emit(artifact, "project-helper", pins["byte"], selected["byte"])
                span_args = pins["span"] + pins["offset"][:2] + pins["byte"][:2]
                span = emit(artifact, "project-frame", span_args, selected["span"])
                for name, emitted in (("offset", offset), ("byte", byte)):
                    symbol = f"pinned_{pins[name][0]}_{pins[name][1]}".encode()
                    assert b"fn " + symbol + b"(" in emitted and symbol + b"(" in span
                assert span == emit(artifact, "project-frame", span_args, selected["span"])
                assert b"while index < count" in span and b"index.checked_add(1)?" in span
                compare_reference(work, offset + byte + span, reference)
                check_rejections(artifact, selected, span_args, pins)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_own_frame_loop_e2e: passed")


if __name__ == "__main__":
    main()
