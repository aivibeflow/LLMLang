"""Check the native selected-fields handoff against the compiler's own guard."""

import argparse
import json
import os
from pathlib import Path
import shutil
import sys

import bootstrap_scalar_own_guard_e2e as guard
import bootstrap_spg_framing_e2e as reader_test
from bootstrap_scalar_call_projection_e2e import field_spans
from mcp_e2e import server, shutdown_suite_daemons
from stage0_kernel_e2e import prepare_bundle

TOOLS = Path(__file__).resolve().parents[4] / "tools"
sys.path.insert(0, str(TOOLS))

from bootstrap import selected_fields
from bootstrap_conformance import Run, check_equal, digest, input_files, native_artifact, require


class NativeGuardFixture:
    """Publish the existing exact guard with the reader's declaration profile."""

    def __init__(self, client):
        self.client = client

    def call(self, method, request):
        if method == "apply_change_set":
            operations = [
                {**operation, "arch": "x86_64", "os": "linux"}
                if operation["op"] == "bind" else operation
                for operation in request["operations"]
            ]
            for name, version in (("builtin", "0.4.32"), ("stdlib", "0.9.41")):
                operations.append({"op": "pin_dependency", "name": name, "version": version,
                                   "expected_version": None})
            request = {**request, "operations": operations}
        return self.client.call(method, request)


def retained_fields(data, width, pin):
    """Find the expected exact row for an independent test assertion."""
    spans = field_spans(data)
    assert len(spans) % width == 0, spans
    row, = (i for i in range(0, len(spans), width) if data[spans[i]] == pin)
    return data[spans[row].start - 4:spans[row + width - 1].stop]


def check(args):
    stage0, mcp, reader, kernel, rustc, linker = (
        path.resolve(strict=True)
        for path in (args.stage0, args.server, args.reader, args.kernel, args.rustc, args.linker)
    )
    root = args.output.resolve()
    run = Run(root, root / "unused-cargo")
    run.environment["Z3"] = os.environ["Z3"]
    bundle = root / "selector-bundle"
    package = guard.PACKAGES / "bootstrap_selected_fields"
    index = prepare_bundle(bundle, package)
    (bundle / "stage0-bundle.json").write_text(json.dumps(index) + "\n", encoding="utf-8")
    source, repeat = root / "selector.rs", root / "selector-repeat.rs"
    run.emit("stage0-emit-selector", stage0, bundle, source)
    run.emit("stage0-reemit-selector", stage0, bundle, repeat)
    check_equal(source, repeat)
    selector = root / "selector"
    run.build("build-selector", rustc, linker, source, selector)

    def observe(observer, label, directory, table):
        result = run.command(f"{label}-observe-{table}", observer, table,
                             directory / f"{table}.index.json",
                             stdin_path=directory / f"{table}.dump")
        require(result.stdout and not result.stderr, f"{label}: observer did not produce {table}")
        return result.stdout

    with server(mcp, root / "mcp-state") as client:
        for name in ("builtin", "syscalls", "stdlib"):
            client.call("import_package", {"path": str(guard.PACKAGES / name)})
        reader_snapshot = client.call("import_package", {
            "path": str(guard.PACKAGES / "bootstrap_spg_framing"),
        })
        observer = root / "byte-observer"
        shutil.copy2(reader_test.make_byte_observer(client, reader_snapshot), observer)
        argv = [sys.executable, "-B", selected_fields.__file__, "--reader", reader,
                "--observer", observer, "--selector", selector]

        original = Path(args.compiler_package).resolve(strict=True)
        compiler = client.call("import_package", {"path": str(original)})
        interface, binding, required = reader_test.selected_pins(client, compiler, original)
        impl = binding["implHash"]
        functions = observe(observer, "compiler", original, "functions")
        signatures = observe(observer, "compiler", original, "function_signatures")
        function = retained_fields(functions, 6, impl.encode("ascii"))
        signature_key = function[field_spans(function)[3]]
        expected = function + retained_fields(signatures, 2, signature_key)
        result = run.command("selected-compiler-main", *argv, original, interface)
        require((result.stdout, result.stderr) == (expected, b""), "selected compiler fields differ")

        for label, arguments in (
            ("missing-interface", [original, "bootstrap_scalar.absent"]),
            ("wrong-implementation", ["--pins", "0" * 64, required, original, interface]),
            ("wrong-contract", ["--pins", impl, "0" * 64, original, interface]),
        ):
            rejected = run.command(label, *argv, *arguments, exit_status=1)
            require((rejected.stdout, rejected.stderr) == (b"", b"BindingFailed: exited with status 1\n"),
                    f"{label}: unexpected rejection")

        selected, pins = guard.publish_exact_slice(NativeGuardFixture(client), compiler["snapshot_id"])
        capacity = Path(selected["package_path"])
        functions = observe(observer, "guard", capacity, "functions")
        signatures = observe(observer, "guard", capacity, "function_signatures")
        guard_fields = run.command("selected-own-guard", *argv, capacity, guard.INTERFACE)
        again = run.command("selected-own-guard-repeat", *argv, capacity, guard.INTERFACE)
        require(guard_fields.stdout == again.stdout == functions + signatures
                and not guard_fields.stderr and not again.stderr, "selected guard fields differ")

        projected = run.command("project-own-guard", kernel, "project-guard", *pins,
                                stdin_path=root / "selected-own-guard.stdout")
        require(projected.stdout.startswith(b"LSX") and not projected.stderr, "guard projection failed")
        emitted = run.command("emit-own-guard", kernel, stdin_path=root / "project-own-guard.stdout")
        require(emitted.stdout and not emitted.stderr, "guard emission failed")
        native = client.call("build_package", {"snapshot_id": selected["snapshot_id"],
                                              "target": "linux-x86_64"})
        guard.compare_reference(root, emitted.stdout, native)
        guard_package = root / "own-guard-package"
        shutil.copytree(capacity, guard_package)

    for label, function_rows, signature_rows, impl, contract in (
        ("absent-selected-row", functions, signatures, "0" * 64, pins[1]),
        ("wrong-row-contract", functions, signatures, pins[0], "0" * 64),
        ("duplicate-selected-row", functions + functions, signatures, pins[0], pins[1]),
        ("duplicate-signature", functions, signatures + signatures, pins[0], pins[1]),
        ("truncated-signature", functions, signatures[:-1], pins[0], pins[1]),
        ("missing-signature", functions, b"", pins[0], pins[1]),
    ):
        packet = root / f"{label}.stdin"
        packet.write_bytes(len(function_rows).to_bytes(4, "little") + function_rows + signature_rows)
        result = run.command(label, selector, impl, contract, stdin_path=packet, exit_status=1)
        require(not result.stdout and not result.stderr, f"{label}: unexpected native rejection")

    evidence = root / "evidence.json"
    evidence.write_text(json.dumps({
        "scope": "native-selected-fields-handoff",
        "artifacts": {name: native_artifact(path) for name, path in
                      {"stage0": stage0, "reader": reader, "observer": observer,
                       "selector": selector, "kernel": kernel}.items()},
        "selector_rust_sha256": digest(source),
        "inputs": {str(path): input_files(path) for path in (bundle, original, guard_package)},
        "own_guard_projection_pins": list(pins),
        "commands": run.commands,
    }, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(f"Native selected-fields handoff passed. Evidence: {evidence}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("stage0", "server", "reader", "kernel", "compiler-package", "rustc", "linker", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    try:
        check(parser.parse_args())
    finally:
        shutdown_suite_daemons()
