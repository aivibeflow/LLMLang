"""Run the checked-in CLI process contracts with explicit compiler provenance."""

import argparse
from contextlib import ExitStack, contextmanager
import importlib
import json
import os
import runpy
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
from unittest.mock import patch

from bootstrap import seed_suite
from bootstrap.native_entry_handoff_audit import checked_elf, load_receipt, verify_revision
from bootstrap.native_launch_producer import archive
from bootstrap.native_offline_seed import DISPATCH_REVISION, DISPATCH_SNAPSHOT, DISPATCH_TREE
from bootstrap.native_source_bundle import READER, READER_REVISION, verify_bundle
from bootstrap.native_source_seam import IsolatedTransport, RUNTIME_FILES, SILENT
from bootstrap_conformance import (
    BootstrapError, Run, check_equal, digest, executable, input_files, native_artifact, require,
)


EXAMPLES = Path("draft/examples")
SERVER = Path("draft/build/server")
PROGRAMS = {
    "0001-hello-world": "58da64c0065c0b98706c5bd807eb8be9528812fad3d9bc6415e93dbdf3950375",
    "0002-echo": "b60b169b7ac668ab38951698f6c33323ef12c0804ead767551b0dfaa52f00227",
    "0003-calculator": "a1d16f49cbb4e603a42722000fd9359d0f96dcc2bdff3120859bf3780d41c1dc",
}


def read_cases(package):
    rules = json.loads((package / "contract_rules.json").read_bytes())
    cases = sorted((rule["predicate"]["process"] for rule in rules if rule["kind"] == "process_case"),
                   key=lambda case: case["id"])
    require(cases and len({case["id"] for case in cases}) == len(cases),
            f"{package.name}: missing or duplicate process cases")
    return cases


@contextmanager
def stdout_target(sink):
    with ExitStack() as stack:
        if sink == "capture":
            target = subprocess.PIPE
        elif sink == "full":
            target = stack.enter_context(open("/dev/full", "wb", buffering=0))
        else:
            require(sink == "broken_pipe", f"unsupported stdout sink {sink}")
            reader, writer = os.pipe()
            os.close(reader)
            target = stack.enter_context(os.fdopen(writer, "wb", buffering=0))
        yield target


def observe_cases(artifact, cases, work):
    observations = []
    for case in cases:
        args = case.get("args", [])
        stdin = case.get("stdin", "")
        sink = case["stdoutSink"]
        expected = {stream: case.get(stream, {}).get("hexBytes") for stream in ("stdout", "stderr")}
        with stdout_target(sink) as stdout, tempfile.TemporaryDirectory(dir=work) as cwd:
            result = subprocess.run(
                [os.fsencode(artifact), *map(bytes.fromhex, args)], input=bytes.fromhex(stdin),
                stdout=stdout, stderr=subprocess.PIPE, env={}, cwd=cwd, timeout=5,
            )
        actual = {"stdout": None if result.stdout is None else result.stdout.hex(), "stderr": result.stderr.hex()}
        status = result.returncode
        exit_ok = (status == case["exit"]["code"] if "code" in case["exit"]
                   else case["exit"] == {"nonzero": True}
                   and (status > 0 or (sink == "broken_pipe" and status == -signal.SIGPIPE)))
        observations.append({
            "case": case["id"], "argv_hex": args, "stdin_hex": stdin, "stdout_sink": sink,
            "expected": expected | {"exit": case["exit"]}, "observed": actual | {"exit": status},
            "matched": exit_ok and all(expected[k] is None or expected[k] == actual[k] for k in actual),
        })
    return observations


def seed_artifacts(args, run, source, server, rustc, z3, boogie):
    sys.path.insert(0, str(source / SERVER / "tests"))
    protocol = importlib.import_module("mcp_e2e")
    results = {}
    gate = None
    environment = {"RUSTC": str(rustc), "Z3": str(z3), "TMPDIR": str(run.root / "tmp")}
    if boogie is not None:
        environment["BOOGIE"] = str(boogie)
    with patch.dict(os.environ, environment):
        try:
            with protocol.server(server, run.root / "seed-state") as client:
                for name in seed_suite.DEPENDENCIES:
                    result = client.call("import_package", {"path": str(source / seed_suite.PACKAGES / name)})
                    require(result["snapshot_id"] == seed_suite.SNAPSHOTS[name], f"{name}: dependency snapshot differs")
                for name, snapshot in PROGRAMS.items():
                    imported = client.call("import_package", {"path": str(source / EXAMPLES / name)})
                    require(imported["snapshot_id"] == snapshot, f"{name}: example snapshot differs")
                    request = {"snapshot_id": snapshot, "target": "linux-x86_64", "optimize": False}
                    response = client.client.call_tool("build_package", request)
                    cases = read_cases(source / EXAMPLES / name)
                    result = response.get("structuredContent")
                    if response.get("isError"):
                        error = result or json.loads(response["content"][0]["text"])
                        report = error.get("verification", {}).get("report", {}).get("report", {})
                        results[name] = {
                            "build_request": request,
                            "compile_failure": {"code": error["code"], "message": error["message"],
                                                "diagnostic": report.get("diagnostic")},
                            "cases": [], "pending_case_ids": [case["id"] for case in cases],
                        }
                        continue
                    artifact = Path(result["artifact"])
                    results[name] = {"build_request": request, "artifact": native_artifact(artifact),
                                     "cases": observe_cases(artifact, cases, run.root)}
                if args.gate_receipt:
                    gate = probe_dispatcher(args, run, source, client)
        finally:
            protocol.shutdown_suite_daemons()
    return results, gate


def staged_artifacts(run, source, stages, rustc, linker):
    require(not stages[0].samefile(stages[1]), "stage compilers must be distinct files")
    results = {}
    for level, compiler in zip(("stage1", "stage2"), stages, strict=True):
        programs = {}
        for name in PROGRAMS:
            label = f"{level}-{name}"
            package = source / EXAMPLES / name
            output = run.root / f"{label}.rs"
            run.emit(f"emit-{label}", compiler, package, output)
            binary = run.root / label
            programs[name] = {"artifact": run.build(f"build-{label}", rustc, linker, output, binary),
                              "rust_sha256": digest(output),
                              "cases": observe_cases(binary, read_cases(package), run.root)}
        results[level] = {"compiler": native_artifact(compiler), "programs": programs}
    for name in PROGRAMS:
        a, b = (results[key]["programs"][name] for key in ("stage1", "stage2"))
        check_equal(run.root / f"stage1-{name}.rs", run.root / f"stage2-{name}.rs")
        require(a["cases"] == b["cases"], f"{name}: stages differ in process results")
    return results


def build_observer(args, run, client, expected_snapshot):
    root = run.root / "seed-observer-source"
    root.mkdir()
    test = SERVER / "tests/bootstrap_spg_framing_e2e.py"
    package = seed_suite.PACKAGES / READER
    archive(args.checkout, READER_REVISION, [test, package], root)
    imported = client.call("import_package", {"path": str(root / package)})
    require(imported["snapshot_id"] == expected_snapshot, "seed observer source snapshot differs")
    artifact = runpy.run_path(str(root / test))["make_byte_observer"](client, imported)
    return native_artifact(Path(artifact))


def probe_dispatcher(args, run, source, client):
    proof = load_receipt(args.gate_receipt, args.gate_sha256, "isolated-authenticated-row-dispatcher")
    require((proof["source_revision"], proof["source_tree"], proof["seed_snapshot"])
            == (DISPATCH_REVISION, DISPATCH_TREE, DISPATCH_SNAPSHOT), "unexpected dispatcher proof")
    reader, _, provenance = verify_bundle(args.reader_bundle_receipt.resolve(strict=True))
    require(provenance["kernel_revision"] == DISPATCH_REVISION, "expected the v22 reader receipt")
    bwrap = executable(args.bwrap)
    require(proof["host_tools"].get(str(bwrap)) == digest(bwrap), "bubblewrap differs from the dispatcher proof")
    require(all(proof["host_tools"].get(path) == digest(Path(path)) for path in RUNTIME_FILES),
            "runtime differs from the dispatcher proof")
    calls = []
    reader_transport = IsolatedTransport(bwrap, reader, reader)
    reader_transport.commands = calls
    deps = tuple(seed_suite.SNAPSHOTS[name] for name in ("builtin", "stdlib"))
    results = {}
    observer = None
    for name, snapshot in PROGRAMS.items():
        package = source / EXAMPLES / name
        # These packages each have one binding. The generated reader checks
        # the selected implementation, contract, and signature against SPG.
        binding, = json.loads((package / "bindings.json").read_bytes())
        row, = (row for row in json.loads((package / "functions.json").read_bytes())
                if row["implHash"] == binding["implHash"])
        pins = (row["implHash"], row["providedContractHash"], row["functionSignatureHash"])
        reader_name = f"{name}:selected-fields"
        try:
            fields = reader_transport.call(reader_name, reader, "selected-fields",
                                           package, f"{name}.main", snapshot, *pins)
            field_origin = {"producer": "generated_reader"}
        except BootstrapError:
            require(calls and calls[-1]["name"] == reader_name and calls[-1]["exit"] == 1
                    and calls[-1]["stdout_sha256"] == calls[-1]["stderr_sha256"] == SILENT,
                    f"{name}: unexpected selected-fields failure")
            if observer is None:
                observer = build_observer(args, run, client, provenance["reader_snapshot"])
            observe = importlib.import_module("bootstrap_scalar_own_validator_e2e").observe_functions
            fields = observe(observer["path"], package, {name: pins})[name]
            field_origin = {"producer": "native_seed_observer", "artifact": observer,
                            "reader_source_revision": READER_REVISION}
        require(0 < len(fields) <= 16384, f"{name}: expected bounded selected fields")
        gate = []
        for level in ("O0", "O3"):
            for step in proof["levels"][level]["passes"]:
                producer = step["producer"]
                candidate, _ = checked_elf(Path(producer["build"]["artifact"]["path"]),
                                           producer["executed_elf_sha256"], producer["assembled_rust_sha256"])
                transport = IsolatedTransport(bwrap, reader, candidate)
                transport.commands = calls
                transport.call(f"{name}:{level}-producer-{step['generation']}:compile-gate", candidate,
                               "project-launcher-projector", *pins, *deps, stdin=fields, status=1)
                gate.append(calls[-1] | {"stdout_hex": "", "stderr_hex": "", "classification": "compile_gate_refusal"})
        results[name] = {"snapshot": snapshot, "entry_pins": dict(zip(("implementation", "contract", "signature"), pins)),
                         "reader_call": next(call for call in calls if call["name"] == reader_name),
                         "field_origin": field_origin, "gate_calls": gate}
    return results


def prove(args, run):
    verify_revision(args.checkout, DISPATCH_REVISION, DISPATCH_TREE)
    paths = [*(EXAMPLES / name for name in PROGRAMS),
             *(seed_suite.PACKAGES / name for name in seed_suite.DEPENDENCIES)]
    if args.server:
        paths.append(SERVER)
    source = run.root / "sources"
    source.mkdir()
    archive(args.checkout, DISPATCH_REVISION, paths, source)
    pins = {str(path): input_files(source / path)
            for path in (*[EXAMPLES / name for name in PROGRAMS],
                         *[seed_suite.PACKAGES / name for name in seed_suite.DEPENDENCIES])}
    for name, snapshot in PROGRAMS.items():
        metadata = json.loads((source / EXAMPLES / name / "package.json").read_bytes())
        require(metadata["snapshot_id"] == snapshot, f"{name}: committed package pin differs")
    rustc, linker, z3 = map(executable, (args.rustc, args.linker, args.z3))
    boogie = executable(args.boogie) if args.boogie else None
    tools = (rustc, linker, z3) if boogie is None else (rustc, linker, z3, boogie)
    artifacts = {"source_revision": DISPATCH_REVISION, "source_tree": DISPATCH_TREE, "input_files": pins,
                 "host_tools": {str(p): digest(p) for p in tools}}
    if args.server:
        artifacts["scope"] = "native-seed-runtime-baseline"
        artifacts["server"] = native_artifact(executable(args.server))
        programs, gate = seed_artifacts(args, run, source, args.server.resolve(strict=True), rustc, z3, boogie)
        artifacts["programs"] = programs
        runs = [programs]
        if gate is not None:
            artifacts["compile_gate"] = gate
    else:
        artifacts["scope"] = "two-compiler-example-case-conformance"
        stages = tuple(map(executable, (args.stage1, args.stage2)))
        artifacts["stages"] = staged_artifacts(run, source, stages, rustc, linker)
        runs = [stage["programs"] for stage in artifacts["stages"].values()]
    require(all(input_files(source / path) == hashes for path, hashes in pins.items()), "runtime inputs changed")
    artifacts["passed"] = all(program["cases"] and all(case["matched"] for case in program["cases"])
                              for programs in runs for program in programs.values())
    artifacts["build_commands"] = run.commands
    return artifacts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_mutually_exclusive_group(required=True)
    sub.add_argument("--server", type=Path)
    sub.add_argument("--stage1", type=Path)
    parser.add_argument("--stage2", type=Path)
    parser.add_argument("--boogie", type=Path)
    for name in ("checkout", "output", "rustc", "linker", "z3", "cargo-home"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--gate-receipt", type=Path)
    parser.add_argument("--gate-sha256")
    parser.add_argument("--reader-bundle-receipt", type=Path)
    parser.add_argument("--bwrap", type=Path, default=Path("/usr/bin/bwrap"))
    args = parser.parse_args()
    if bool(args.stage1) != bool(args.stage2):
        parser.error("provide both stage compilers")
    gate = (bool(args.gate_receipt), bool(args.gate_sha256), bool(args.reader_bundle_receipt))
    if any(gate) and (not args.server or not all(gate)):
        parser.error("the seed compile-gate probe requires all three receipt arguments")
    run = None
    try:
        run = Run(args.output.resolve(), args.cargo_home.resolve(strict=True))
        evidence = prove(args, run)
        path = run.root / "evidence.json"
        path.write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        print(path)
        return int(not evidence["passed"])
    except (AssertionError, BootstrapError, KeyError, OSError, ValueError, subprocess.SubprocessError) as exc:
        if run is not None:
            (run.root / "failure.json").write_text(json.dumps({
                "error": str(exc), "commands": run.commands,
            }, indent=2) + "\n", encoding="utf-8")
        print(exc, file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
