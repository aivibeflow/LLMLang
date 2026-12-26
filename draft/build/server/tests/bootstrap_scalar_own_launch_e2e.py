"""Build the projected normal compiler executable with pinned stdio providers."""

import argparse
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans
from bootstrap_scalar_e2e import PACKAGES, kernel, run_rust
from bootstrap_scalar_lsc_e2e import call, frame
from bootstrap_scalar_lsw_e2e import wide_program
from bootstrap_scalar_lsx_e2e import constant, record
from bootstrap_scalar_own_frame_loop_e2e import emit
from bootstrap_scalar_own_guard_e2e import rows
from bootstrap_scalar_own_validator_e2e import (
    cases,
    observe_functions,
    project_validator_closure,
    publish_exact_validator,
)
from mcp_e2e import server, shutdown_suite_daemons


TARGET = "linux-x86_64"
LAUNCH = "() -> U8"
STDIO = ("stdin", "read", "stdout", "write_all")


def read_json(package, table):
    return json.loads((package / f"{table}.json").read_text())


def signature_row(client, snapshot, text):
    signatures = rows(client, snapshot, "function_signatures")
    signature, = (key for key, item in signatures.items() if item["functionSignatureContent"] == text)
    fn, = (
        row for row in rows(client, snapshot, "functions").values()
        if row["functionSignatureHash"] == signature
    )
    return fn


def assert_stdio_bindings(client, provider, stdlib, core, launch_impl):
    def bindings(snapshot):
        interfaces = rows(client, snapshot, "interfaces")
        return {
            interfaces[row["interfaceHash"]]["name"]: row["implHash"]
            for row in rows(client, snapshot, "bindings").values()
            if row["arch"] in ("", "x86_64") and row["os"] in ("", "linux")
        }

    supplied = bindings(provider)
    expected = bindings(stdlib)
    stdlib_functions = rows(client, stdlib, "functions")
    core_calls = rows(client, core, "verification_obligations").values()
    bridge_calls = rows(client, provider, "verification_obligations").values()

    for name in STDIO:
        implementation = expected[f"stdlib.io.{name}"]
        contract = stdlib_functions[implementation]["providedContractHash"]
        for calls, caller in (
            (core_calls, launch_impl),
            (bridge_calls, supplied[f"bootstrap_scalar_stdio.{name}"]),
        ):
            assert any(
                row.get("callerImplHash") == caller
                and row.get("calleeImplHash") == implementation
                and row.get("callerRequiredContractHash") == contract
                for row in calls
            ), (name, caller, implementation, contract)
    return {name: f"llmlang_source_{implementation}" for name, implementation in supplied.items()}


def rejected_projection(artifact, data, args):
    for index, pin in enumerate(args):
        changed = list(args)
        changed[index] = corrupt_hash(pin.encode(), 0).decode()
        emit(artifact, "project-launch", changed, data, status=1)

    fields = field_spans(data)
    for span, original, replacement in (
        (fields[1], b"limit: Usize = 1285", b"limit: Usize = 1286"),
        (fields[4], b"x86_64", b"aarch64"),
        (fields[5], b"linux", b"not-linux"),
    ):
        payload = data[span]
        assert original in payload
        updated = payload.replace(original, replacement, 1)
        mutated = data[:span.start - 4] + len(updated).to_bytes(4, "little") + updated + data[span.stop:]
        emit(artifact, "project-launch", args, mutated, status=1)
    emit(artifact, "project-launch", args, data[:-1], status=1)


def compiler_inputs():
    standalone = {
        name: (data, 0 if accepted else 1)
        for name, (data, arity, accepted) in cases().items() if arity == 255
    }
    helper = wide_program(record("p"), record("p", 1), record("-", 0, 1), arity=2)
    caller = wide_program(constant(20), constant(3), call(first=0, second=1))
    paired = frame(helper, caller)
    return {
        **standalone, "LSC module with exact local target": (paired, 0),
        "truncated LSC header": (paired[:4], 1),
        "out-of-range LSC split": (paired[:3] + b"\xff\xff" + paired[5:], 1),
        "wrong LSC helper profile": (paired[:7] + b"1" + paired[8:], 1),
        "truncated LSC caller": (paired[:-1], 1),
        "empty process input": (b"", 1),
    }


def assert_status(artifact, status, *, args=(), **io):
    result = subprocess.run([artifact, *args], capture_output=False, stderr=subprocess.PIPE,
                            timeout=10, **io)
    assert (result.returncode, result.stderr) == (status, b""), result
    if result.stdout is not None and status:
        assert result.stdout == b"", result


def compare_processes(work, native, projected):
    inputs = compiler_inputs()
    for name, (data, status) in inputs.items():
        assert kernel(projected, data, status=status) == kernel(native, data, status=status), name

    data, _ = inputs["scalar arithmetic"]
    for artifact in (native, projected):
        assert_status(artifact, 1, args=("unsupported-option",), input=data, stdout=subprocess.PIPE)
        with open(os.devnull, "wb") as nonreadable:
            assert_status(artifact, 2, stdin=nonreadable, stdout=subprocess.PIPE)
        directory = os.open(work, os.O_RDONLY | os.O_DIRECTORY)
        try:
            assert_status(artifact, 2, stdin=directory, stdout=subprocess.PIPE)
        finally:
            os.close(directory)
        with open(os.devnull, "rb") as nonwritable:
            assert_status(artifact, 2, input=data, stdout=nonwritable)
        with open("/dev/full", "wb") as full:
            assert_status(artifact, 2, input=data, stdout=full)
        read_end, write_end = os.pipe()
        os.close(read_end)
        try:
            assert_status(artifact, 2, input=data, stdout=write_end)
        finally:
            os.close(write_end)

    paired, _ = inputs["LSC module with exact local target"]
    run_rust(work, kernel(projected, paired), b"assert_eq!(scalar(), Some(17));")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("reader_checkout", type=Path)
    parser.add_argument("--output", type=Path, help="copy the verified O3 compiler to this path")
    args = parser.parse_args()
    reader = args.reader_checkout.resolve()
    make_observer = runpy.run_path(
        str(reader / "draft/build/server/tests/bootstrap_spg_framing_e2e.py")
    )["make_byte_observer"]
    core_package = PACKAGES / "bootstrap_scalar"
    provider_package = Path(__file__).resolve().parent / "fixtures/bootstrap_scalar_stdio"
    dependencies = read_json(core_package, "manifest")["dependencies"]

    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        try:
            with server(args.server.resolve(), work / "state") as client:
                imported = {
                    name: client.call("import_package", {"path": str(PACKAGES / name)})
                    for name in ("builtin", "syscalls", "darwin_io", "stdlib")
                }
                provider_dependencies = read_json(provider_package, "manifest")["dependencies"]
                assert provider_dependencies == {name: item["version"] for name, item in imported.items()}
                for name, item in imported.items():
                    assert item["snapshot_id"] == read_json(PACKAGES / name, "package")["snapshot_id"]
                provider = client.call("import_package", {"path": str(provider_package)})
                core = client.call("import_package", {"path": str(core_package)})
                reader_snapshot = client.call("import_package", {
                    "path": str(reader / "draft/packages/bootstrap_spg_framing"),
                })
                observer = make_observer(client, reader_snapshot)

                entry = signature_row(client, core["snapshot_id"], "(args: LaunchArgs) -> ExitStatus")
                run = signature_row(client, core["snapshot_id"], LAUNCH)
                assert any(
                    row.get("callerImplHash") == entry["implHash"]
                    and row.get("calleeImplHash") == run["implHash"]
                    and row.get("callerRequiredContractHash") == run["providedContractHash"]
                    for row in rows(client, core["snapshot_id"], "verification_obligations").values()
                )
                symbols = assert_stdio_bindings(
                    client, provider["snapshot_id"], imported["stdlib"]["snapshot_id"],
                    core["snapshot_id"], run["implHash"],
                )
                seed = client.call("build_package", {"snapshot_id": core["snapshot_id"], "target": TARGET})
                artifact = seed["artifact"]
                replay, pins = publish_exact_validator(
                    client, core["snapshot_id"], emitter_dependencies=dependencies,
                )
                selected = observe_functions(observer, Path(replay["package_path"]), pins)
                modules, validator, _ = project_validator_closure(artifact, pins, selected)
                emitter_args = pins["emit"] + tuple(imported[name]["snapshot_id"] for name in ("builtin", "stdlib"))
                emitter = emit(artifact, "project-emitter", emitter_args, selected["emit"])

                launch_pins = (run["implHash"], run["providedContractHash"], run["functionSignatureHash"])
                launch_row = observe_functions(observer, core_package, {"launch": launch_pins})["launch"]
                launch_args = launch_pins + (provider["snapshot_id"],)
                launch = emit(artifact, "project-launch", launch_args, launch_row)
                assert launch == emit(artifact, "project-launch", launch_args, launch_row)
                for symbol in symbols.values():
                    assert re.search(rb"llmlang_native::" + symbol.encode() + rb"\s*\(", launch), symbol
                rejected_projection(artifact, launch_row, launch_args)

                source = work / "compiler.rs"
                source.write_bytes(b"".join([*modules, validator, emitter, launch]))
                for optimize in (False, True):
                    level = 3 if optimize else 0
                    library = client.call("build_package", {
                        "snapshot_id": provider["snapshot_id"], "target": TARGET, "optimize": optimize,
                    })
                    assert library["exports"] == symbols
                    native = client.call("build_package", {
                        "snapshot_id": core["snapshot_id"], "target": TARGET, "optimize": optimize,
                    })
                    projected = work / f"compiler-O{level}"
                    subprocess.run([
                        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
                        "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
                        "--extern", f"llmlang_native={library['artifact']}",
                        str(source), "-o", str(projected),
                    ], check=True, timeout=45)
                    compare_processes(work, native["artifact"], projected)
                    print(f"O{level}: {len(compiler_inputs())} frame cases and six process failure cases matched")
                if args.output is not None:
                    shutil.copy2(projected, args.output)
        finally:
            shutdown_suite_daemons()
    print("bootstrap_scalar_own_launch_e2e: passed")


if __name__ == "__main__":
    main()
