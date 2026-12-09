"""Lower the unchanged LLMLang emitter and compare both native build levels."""

import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans
from bootstrap_scalar_e2e import PACKAGES
from bootstrap_scalar_lsc_e2e import call
from bootstrap_scalar_lsb_e2e import storage_program, write
from bootstrap_scalar_lsw_e2e import advance, array, wide_program
from bootstrap_scalar_lsx_e2e import constant, program, record
from bootstrap_scalar_own_frame_loop_e2e import emit
from bootstrap_scalar_own_validator_e2e import (
    EMITTER_INTERFACE,
    INTERFACE,
    cases,
    observe_functions,
    project_validator_closure,
    publish_exact_validator,
)
from mcp_e2e import server, shutdown_suite_daemons


def fixtures():
    results = [(name, frame, False, arity, valid) for name, (frame, arity, valid) in cases().items()]
    for arity in range(3):
        records = [record("p", i) for i in range(arity)]
        helper = wide_program(*records, constant(6), arity=arity)
        caller = wide_program(constant(3), constant(4), call(second=int(arity == 2), first=0))
        results += [
            (f"helper header {arity}", helper, True, 255, True),
            (f"caller arity {arity}", caller, False, arity, True),
        ]
    results += [
        ("bounded cursor", wide_program(array(1285), record("l", 0), constant(1),
                                       advance(0, 1, 2)), False, 255, True),
        ("compact storage and narrowing", storage_program(
            record("a", 7), constant(3), constant(254), record("j", 2),
            write(0, 1, 3), record("R", 0, 1), record("k", 5),
        ), False, 255, True),
        ("boolean copy with untaken branch", program(
            record("t", 0), record("q", 0), constant(7), record("b", 1, 5),
            record("r", 2), record("i", 2),
        ), False, 255, True),
    ]
    return results


def write_harness(work, rust, reference):
    native_emit = reference["exports"][EMITTER_INTERFACE]
    native_validate = reference["exports"][INTERFACE]
    fixture_directory = work / "frames"
    fixture_directory.mkdir(exist_ok=True)
    lines = []
    for index, (name, frame, helper, arity, expected) in enumerate(fixtures()):
        (fixture_directory / str(index)).write_bytes(frame)
        lines.append(f"    check({json.dumps(name)}, include_bytes!(\"frames/{index}\"), "
                     f"{str(helper).lower()}, {arity}, {str(expected).lower()});")
    # Well-framed unsupported opcodes reach the emitter's own empty result.
    # Truncated frames are rejected by validate before either emitter is called.
    (fixture_directory / "unsupported").write_bytes(program(record("?")))
    path = work / "emitter.rs"
    path.write_bytes(rust + f"""
fn check(name: &str, input: &[u8], helper: bool, arity: u8, expected: bool) {{
    let native_admitted = llmlang_native::{native_validate}(input, arity);
    let projected_admitted = validate(input, arity);
    assert_eq!(native_admitted, expected, "{{name}} native admission");
    assert_eq!(projected_admitted, expected, "{{name}} projected admission");
    let native = native_admitted.then(|| llmlang_native::{native_emit}(input, helper, arity));
    let projected = projected_admitted.then(|| emit(input, helper, arity));
    assert_eq!(projected, native, "{{name}} emitted bytes");
    if expected {{
        assert!(!projected.unwrap().is_empty(), "{{name}}");
    }}
}}

fn check_mutations(input: &[u8], arity: u8) -> usize {{
    let mut frame = input.to_vec();
    let mut count = 0;
    for (index, &original) in input.iter().enumerate() {{
        for byte in 0..=255 {{
            if byte == original {{ continue; }}
            frame[index] = byte;
            let admitted = llmlang_native::{native_validate}(&frame, arity);
            assert_eq!(validate(&frame, arity), admitted, "operand {{index}}, value {{byte}}");
            if admitted {{
                assert_eq!(emit(&frame, false, arity), llmlang_native::{native_emit}(&frame, false, arity),
                           "operand {{index}}, value {{byte}}");
            }}
            count += 1;
        }}
        frame[index] = original;
    }}
    count
}}

fn main() {{
{chr(10).join(lines)}
    let unsupported = include_bytes!("frames/unsupported");
    assert!(llmlang_native::{native_emit}(unsupported, false, 255).is_empty());
    assert!(emit(unsupported, false, 255).is_empty());
    let count = check_mutations(include_bytes!("frames/0"), 255)
        + check_mutations(include_bytes!("frames/3"), 255)
        + check_mutations(include_bytes!("frames/4"), 255)
        + check_mutations(include_bytes!("frames/5"), 1);
    println!("{{count}} single-byte mutations matched");
}}
""".encode())
    return path


def compare_reference(work, rust, reference, optimize):
    path = write_harness(work, rust, reference)
    level = 3 if optimize else 0
    executable = work / f"emitter-O{level}"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021",
        "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
        "--extern", f"llmlang_native={reference['artifact']}", str(path), "-o", str(executable),
    ], check=True, timeout=30)
    subprocess.run([executable], check=True, timeout=20)
    print(f"O{level}: {len(fixtures())} gated cases and one direct empty emission matched", flush=True)


def check_projection_rejections(artifact, source, args):
    for index, identity in enumerate(args):
        changed = list(args)
        changed[index] = corrupt_hash(identity.encode(), 0).decode()
        emit(artifact, "project-emitter", changed, source, status=1)
    span = field_spans(source)[1]
    body = source[span]
    for original, replacement in (
        (b"0123456789abcdef", b"0123456789abcde0"),
        (b"offset += 5", b"offset += 6"),
        (b"stdlib::extend_from_slice(output,", b"stdlib::to_vec("),
    ):
        changed = body.replace(original, replacement, 1)
        assert changed != body
        mutated = source[:span.start - 4] + len(changed).to_bytes(4, "little") + changed + source[span.stop:]
        emit(artifact, "project-emitter", args, mutated, status=1)
    emit(artifact, "project-emitter", args, source[:-1], status=1)
    emit(artifact, "project-emitter", args, source + b"\0", status=1)


def main():
    executable, reader_checkout = (Path(argument).resolve() for argument in sys.argv[1:])
    reader_package = reader_checkout / "draft/packages/bootstrap_spg_framing"
    reader_test = reader_checkout / "draft/build/server/tests/bootstrap_spg_framing_e2e.py"
    make_observer = runpy.run_path(str(reader_test))["make_byte_observer"]
    kernel_package = PACKAGES / "bootstrap_scalar"
    dependencies = json.loads((kernel_package / "manifest.json").read_text())["dependencies"]

    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        try:
            with server(executable, work / "state") as client:
                imported_deps = {
                    name: client.call("import_package", {"path": str(PACKAGES / name)})
                    for name in ("builtin", "syscalls", "darwin_io", "stdlib")
                }
                dependency_pins = []
                for name in ("builtin", "stdlib"):
                    selected = json.loads((PACKAGES / name / "package.json").read_text())
                    imported = imported_deps[name]
                    assert imported["version"] == dependencies[name] == selected["selection"]["version"]
                    assert imported["snapshot_id"] == selected["snapshot_id"]
                    dependency_pins.append(imported["snapshot_id"])
                reader_snapshot = client.call("import_package", {"path": str(reader_package)})
                observer = make_observer(client, reader_snapshot)
                kernel = client.call("import_package", {"path": str(kernel_package)})
                artifact = client.call("build_package", {
                    "snapshot_id": kernel["snapshot_id"], "target": "linux-x86_64",
                })["artifact"]

                replay, pins = publish_exact_validator(
                    client, kernel["snapshot_id"], emitter_dependencies=dependencies,
                )
                package = Path(replay["package_path"])
                assert json.loads((package / "manifest.json").read_text())["dependencies"] == dependencies
                selected = observe_functions(observer, package, pins)
                modules, validator, _ = project_validator_closure(artifact, pins, selected)
                args = pins["emit"] + tuple(dependency_pins)
                projected = emit(artifact, "project-emitter", args, selected["emit"])
                assert projected == emit(artifact, "project-emitter", args, selected["emit"])
                assert b"pub fn emit(" in projected
                assert b"output.extend_from_slice(" in projected
                assert b"stdlib::extend_from_slice" not in projected
                check_projection_rejections(artifact, selected["emit"], args)

                rust = b"".join([*modules, validator, projected])
                for optimize in (False, True):
                    reference = client.call("build_package", {
                        "snapshot_id": replay["snapshot_id"], "target": "linux-x86_64",
                        "optimize": optimize,
                    })
                    compare_reference(work, rust, reference, optimize)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_own_emitter_e2e: passed")


if __name__ == "__main__":
    main()
