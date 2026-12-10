"""Compile and compare the kernel's stored validator and pinned call closure."""

import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans, observe
from bootstrap_scalar_e2e import PACKAGES
from bootstrap_scalar_lsc_e2e import call
from bootstrap_scalar_lsb_e2e import write
from bootstrap_scalar_lsl_e2e import loop_program
from bootstrap_scalar_lsw_e2e import array, wide_program
from bootstrap_scalar_lsx_e2e import constant, program, record
from bootstrap_scalar_own_frame_loop_e2e import emit, row_bytes
from bootstrap_scalar_own_guard_e2e import rows
from bootstrap_scalar_own_read_e2e import guarded_read
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


INTERFACE = "scalar_own_validator_fixture.validate"
EMITTER_INTERFACE = "scalar_own_validator_fixture.emit"
EMITTER_SIGNATURE = "(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec"
SIGNATURES = {
    "capacity": "(length: I32, capacity: I32) -> I32",
    "span": "(input: ByteSlice, count: I32) -> I32",
    "offset": "(index: I32) -> I32",
    "read": "(input: ByteSlice, offset: I32) -> I32",
    "validate": "(input: ByteSlice, callee_arity: U8) -> Bool",
}


def publish_exact_validator(client, kernel_snapshot, *, emitter_dependencies=None):
    specifications = dict(SIGNATURES)
    if emitter_dependencies is not None:
        specifications["emit"] = EMITTER_SIGNATURE
    signatures = rows(client, kernel_snapshot, "function_signatures")
    functions = rows(client, kernel_snapshot, "functions")
    selected = {}
    for name, text in specifications.items():
        signature, = (row for row in signatures.values() if row["functionSignatureContent"] == text)
        function, = (
            row for row in functions.values() if row["functionSignatureHash"] == signature["functionSignatureHash"]
        )
        selected[name] = function

    for name in ("capacity", "span", "offset", "read"):
        assert selected[name]["implHash"] in selected["validate"]["canonicalBody"]
    for name in ("offset", "read"):
        assert selected[name]["implHash"] in selected["span"]["canonicalBody"]

    created = client.call("create_package", {
        "name": "scalar_own_validator_fixture", "language_version": "2.5.8.1.1",
    })
    workspace_id = created["workspace_id"]

    def replay(change, batch, names, extra):
        ops = [{"op": "put_contract", "id": "plain", "rules": []}]
        ops.extend({
            "op": "put_function", "id": name, "signature": specifications[name],
            "canonical_body": selected[name]["canonicalBody"], "provided_contract": local("plain"),
        } for name in names)
        result = client.call("apply_change_set", apply_request(
            workspace_id, change["revision"], batch, ops + extra,
        ))
        for name in names:
            assert result["identities"][name] == selected[name]["implHash"], result
            assert result["identities"]["plain"] == selected[name]["providedContractHash"], result
        return result

    leaves = ("capacity", "offset", "read")
    setup = [{"op": "set_version", "version": "1", "expected_version": None}]
    if emitter_dependencies is not None:
        setup.extend(
            {"op": "pin_dependency", "name": name, "version": version, "expected_version": None}
            for name, version in emitter_dependencies.items()
        )
    helpers = replay(created, "validator-leaves", leaves, setup)
    span = replay(helpers, "validator-span", ("span",), [])
    exports = ("validate",)
    bindings = [
        {"op": "put_interface", "id": "api", "name": INTERFACE, "public_contract": local("plain")},
        {"op": "bind", "interface": local("api"), "implementation": local("validate"),
         "expected_implementation": None},
    ]
    if emitter_dependencies is not None:
        exports += ("emit",)
        bindings.extend([
            {"op": "put_interface", "id": "emitter_api", "name": EMITTER_INTERFACE,
             "public_contract": local("plain")},
            {"op": "bind", "interface": local("emitter_api"), "implementation": local("emit"),
             "expected_implementation": None},
        ])
    validate = replay(span, "validator-entry", exports, bindings)
    published = client.call("commit_workspace", scope(validate))
    snapshot = published["snapshot_id"]
    assert rows(client, snapshot, "functions") == {row["implHash"]: row for row in selected.values()}
    assert rows(client, snapshot, "function_signatures") == {
        row["functionSignatureHash"]: signatures[row["functionSignatureHash"]] for row in selected.values()
    }
    pins = {
        name: (row["implHash"], row["providedContractHash"], row["functionSignatureHash"])
        for name, row in selected.items()
    }
    return published, pins


def cases():
    scalar = program(constant(4), constant(5), record("+", 0, 1), version=b"LS1")
    guard = program(record("t", 1), constant(8), record("b", 0, 5),
                    constant(2), record("r", 3), record("i", 1))
    loop = loop_program(
        record("p"), constant(0), constant(1), record("m", 0), record("m", 1),
        record("w", 13), record("<", 3, 2), record("x", 6, 13), record("+", 4, 3),
        record("s", 4, 8), record("-", 3, 2), record("s", 3, 10),
        record("e", 5), record("i", 4), arity=1,
    )
    storage = wide_program(array(1285), constant(1284), record("u", 225),
                           write(0, 1, 2), record("R", 0, 1), record("k", 4))
    borrowed = program(record("p"), record("p", 1), constant(-1), guarded_read(0, 1, 2, 0),
                       arity=2, version=b"LSR")
    local_call = wide_program(record("p"), record("p", 1), call(first=1), arity=2)

    return {
        "scalar arithmetic": (scalar, 255, True),
        "guard closes": (guard, 255, True),
        "mutable countdown": (loop, 255, True),
        "wide array read/write": (storage, 255, True),
        "borrowed byte read": (borrowed, 255, True),
        "one-argument local call": (local_call, 1, True),
        "maximum frame": (program(*(constant(1),) * 256, version=b"LS1"), 255, True),
        "oversized frame": (program(*(constant(1),) * 257, version=b"LS1"), 255, False),
        "truncated arithmetic": (scalar[:-1], 255, False),
        "trailing frame byte": (scalar + b"\0", 255, False),
        "inconsistent profile": (b"LS1" + guard[3:], 255, False),
        "use local outside guard": (guard[:-5] + record("i", 3), 255, False),
        "wrong loop exit target": (loop[:4 + 7 * 5] + record("x", 6, 12) + loop[4 + 8 * 5:], 255, False),
        "non-I32 array index": (storage[:9] + record("t", 1) + storage[14:], 255, False),
        "array over capacity": (storage[:4] + array(1286) + storage[9:], 255, False),
        "wrong borrowed operand": (borrowed[:-5] + guarded_read(1, 1, 2, 0), 255, False),
        "missing invocation": (local_call, 255, False),
        "wrong helper target": (local_call[:-5] + call(target=1, first=1), 1, False),
        "wrong helper arity": (local_call, 0, False),
    }


def compare_reference(work, rust, native):
    symbol = native["exports"][INTERFACE]
    fixture_directory = work / "frames"
    fixture_directory.mkdir()
    lines = []
    for index, (name, (frame, arity, expected)) in enumerate(cases().items()):
        fixture = fixture_directory / str(index)
        fixture.write_bytes(frame)
        lines.append(f"    check({json.dumps(name)}, include_bytes!(\"frames/{index}\"), "
                     f"{arity}, {str(expected).lower()});")
    source = work / "validator.rs"
    source.write_bytes(rust + f"""
fn reference(input: &[u8], arity: u8) -> bool {{
    llmlang_native::{symbol}(input, arity)
}}
fn check(name: &str, input: &[u8], arity: u8, expected: bool) {{
    assert_eq!(reference(input, arity), expected, "{{name}}");
    assert_eq!(validate(input, arity), expected, "{{name}}");
}}
fn main() {{
{chr(10).join(lines)}
    let mut compared = 0;
    let seeds: [&[u8]; 6] = [
        include_bytes!("frames/0"), include_bytes!("frames/1"), include_bytes!("frames/2"),
        include_bytes!("frames/3"), include_bytes!("frames/4"), include_bytes!("frames/5"),
    ];
    for (seed, input) in seeds.into_iter().enumerate() {{
        let arity = if seed == 5 {{ 1 }} else {{ 255 }};
        for length in 0..input.len() {{
            let truncated = &input[..length];
            assert_eq!(validate(truncated, arity), reference(truncated, arity));
            compared += 1;
        }}
        let mut mutated = input.to_vec();
        for (offset, &original) in input.iter().enumerate() {{
            for byte in 0..=255 {{
                if byte == original {{ continue; }}
                mutated[offset] = byte;
                assert_eq!(validate(&mutated, arity), reference(&mutated, arity),
                           "seed {{seed}}, byte {{offset}} = {{byte}}");
                compared += 1;
            }}
            mutated[offset] = original;
        }}
    }}
    println!("validator differential passed {{compared}} truncated and byte-mutated cases");
}}
""".encode())
    executable = work / "validator"
    for flags in ([], ["-O"]):
        subprocess.run([
            os.environ.get("RUSTC", "rustc"), "--edition=2021", *flags,
            "--extern", f"llmlang_native={native['artifact']}", str(source), "-o", str(executable),
        ], check=True, timeout=30)
        subprocess.run([executable], check=True, timeout=20)


def check_source_rejections(artifact, row, args):
    for index, pin in enumerate(args):
        changed = list(args)
        changed[index] = corrupt_hash(pin.encode(), 0).decode()
        emit(artifact, "project-validator", changed, row, status=1)
    span = field_spans(row)[1]
    body = row[span]
    for original, mutated in (
        (b"left == b'i' && right == b'i'", b"left == b'i' || right == b'i'"),
        (b"kinds[block_start] = 0", b"kinds[block_start] = b'i'"),
        (b"first + 1 == block_start", b"first + 2 == block_start"),
        (b"b'C' if wide && first == 0", b"b'C' if wide && first == 1"),
    ):
        changed = body.replace(original, mutated, 1)
        assert changed != body, original
        altered = row[:span.start - 4] + len(changed).to_bytes(4, "little") + changed + row[span.stop:]
        emit(artifact, "project-validator", args, altered, status=1)
    emit(artifact, "project-validator", args, row[:-1], status=1)
    emit(artifact, "project-validator", args, row + row, status=1)



def observe_functions(observer, package, pins):
    functions = observe(observer, package, "functions")
    signatures = observe(observer, package, "function_signatures")
    return {
        name: row_bytes(functions, ids[0], 6) + row_bytes(signatures, ids[2], 2)
        for name, ids in pins.items()
    }


def project_validator_closure(artifact, pins, selected):
    modules = [
        emit(artifact, "project-helper", pins[name], selected[name])
        for name in ("capacity", "offset", "read")
    ]
    span_args = pins["span"] + pins["offset"][:2] + pins["read"][:2]
    modules.append(emit(artifact, "project-span-helper", span_args, selected["span"]))
    args = pins["validate"] + sum((pins[name][:2] for name in ("capacity", "span", "offset", "read")), ())
    validator = emit(artifact, "project-validator", args, selected["validate"])
    return modules, validator, args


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
                artifact = client.call("build_package", {
                    "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                })["artifact"]

                replay, pins = publish_exact_validator(client, imported["snapshot_id"])
                reference = client.call("build_package", {
                    "snapshot_id": replay["snapshot_id"], "target": "linux-x86_64",
                })
                package = Path(replay["package_path"])
                selected = observe_functions(observer, package, pins)
                modules, validator, args = project_validator_closure(artifact, pins, selected)
                assert validator == emit(artifact, "project-validator", args, selected["validate"])
                assert b"pub fn validate(" in validator and b"match opcode" in validator
                for name in ("capacity", "span", "offset", "read"):
                    symbol = f"pinned_{pins[name][0]}_{pins[name][1]}(".encode()
                    assert symbol in validator and any(b"fn " + symbol in source for source in modules)
                compare_reference(work, b"".join([*modules, validator]), reference)
                check_source_rejections(artifact, selected["validate"], args)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_own_validator_e2e: passed")


if __name__ == "__main__":
    main()
