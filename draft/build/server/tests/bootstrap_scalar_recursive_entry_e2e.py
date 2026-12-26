"""Regenerate the source-command entry after deleting Stage 0's entry Rust."""

import argparse
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans
from bootstrap_scalar_e2e import PACKAGES, kernel, run_rust
from bootstrap_scalar_lsc_e2e import EXAMPLES
from bootstrap_scalar_own_frame_loop_e2e import emit
from bootstrap_scalar_own_guard_e2e import rows
from bootstrap_scalar_own_launch_e2e import compiler_inputs, signature_row
from bootstrap_scalar_own_validator_e2e import observe_functions
from bootstrap_scalar_recursive_emitter_e2e import compile_rust, digest, pins
from bootstrap_scalar_recursive_launcher_e2e import (
    COMMAND_MAIN, LINK_PREFIX, LINK_SUFFIX, RUNTIME, extract_parent, first_generation, run_cases,
)
from bootstrap_scalar_recursive_validator_e2e import CLOSURE
from mcp_e2e import server, shutdown_suite_daemons


# The producer's only handwritten code is argument and byte transport.
TRANSPORT = b"""
use std::io::{Read, Write};
use std::os::unix::ffi::OsStringExt;

fn main() -> std::process::ExitCode {
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(OsStringExt::into_vec).collect();
    if args.len() != 6 || args[0] != b"project-launcher-projector"
        || args[4..].iter().any(|pin| pin.len() != 64)
    {
        return 1.into();
    }
    let mut input = Vec::new();
    if std::io::stdin().take(16385).read_to_end(&mut input).is_err() {
        return 2.into();
    }
    if input.len() == 16385 {
        return 1.into();
    }
    let output = project_command_entry(&input, &args[1], &args[2], &args[3], &args[4..].concat());
    if output.is_empty() {
        return 1.into();
    }
    if std::io::stdout().write_all(&output).is_err() {
        return 2.into();
    }
    0.into()
}
"""


def call_pins(body):
    return re.findall(r'call\s*\("([a-f0-9]{64})"\s*,\s*"([a-f0-9]{64})"', body)


def prepare_producer(client, observer, packages, parent, parent_snapshot, prepared, receipt):
    core = PACKAGES / "bootstrap_scalar"
    snapshot = packages["bootstrap_scalar"]["snapshot_id"]
    deps = tuple(packages[name]["snapshot_id"] for name in ("builtin", "stdlib"))
    functions = rows(client, snapshot, "functions")
    selector = signature_row(
        client, snapshot,
        "(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, links: ByteSlice, full: Bool) -> ByteVec",
    )
    main = signature_row(client, snapshot, "(args: LaunchArgs) -> ExitStatus")
    assert pins(selector)[:2] in call_pins(main["canonicalBody"])
    assert COMMAND_MAIN in selector["canonicalBody"]
    guard_pin = call_pins(selector["canonicalBody"])[0]
    guard = functions[guard_pin[0]]
    assert pins(guard)[:2] == guard_pin and COMMAND_MAIN in guard["canonicalBody"]
    field_pin, lower_pin = call_pins(guard["canonicalBody"])
    field = functions[field_pin[0]]
    lower = functions[lower_pin[0]]
    for row, pin in ((field, field_pin), (lower, lower_pin)):
        assert pins(row)[:2] == pin

    identities = {
        "project_command_entry": pins(guard),
        "lower_command_entry": pins(lower),
        "field_end": pins(field),
    }
    observed = observe_functions(observer, core, identities)
    old_entry = signature_row(client, parent_snapshot, "(args: LaunchArgs) -> ExitStatus")
    assert old_entry["implHash"] == COMMAND_MAIN
    archived = observe_functions(observer, parent, {"entry": pins(old_entry)})["entry"]
    assert digest(archived) == receipt["source_rows"]["command_main"]["framed_row_sha256"]
    argv = ("project-launcher-projector", *pins(old_entry), *deps)
    bad_snapshot = corrupt_hash(argv[-1].encode(), 0).decode()
    scope = field_spans(archived)[4]
    assert archived[scope] == b"x86_64"
    bad_arch = archived[:scope.start] + b"arm_64" + archived[scope.stop:]
    requests = [
        ("canonical-entry", argv, archived, 0),
        ("entry-bad-snapshot", (*argv[:-1], bad_snapshot), archived, 1),
        ("entry-wrong-arch", argv, bad_arch, 1),
        ("entry-truncated", argv, archived[:-1], 1),
    ]
    for level, initial in prepared.items():
        seed = initial["seed"]
        producer = {
            name: emit(seed, "project-launcher-projector", identities[name] + deps, observed[name])
            for name in ("project_command_entry", "lower_command_entry")
        }
        producer["field_end"] = initial["source_modules"]["field_end"]
        assert run_cases(seed, requests)["canonical-entry"] == initial["source_modules"]["command_main"]
        initial["entry_producer"] = producer
        label = f"O{level}"
        level_receipt = receipt["levels"][label]
        level_receipt["entry_producer_stage0_inputs"] = {
            name: {"origin": "stage0", "rust_sha256": digest(rust),
                   "implementation": identities[name][0],
                   "canonical_row_sha256": digest(observed[name]),
                   "producer_elf_sha256": level_receipt["stage0_seed_elf_sha256"]}
            for name, rust in producer.items()
        }
    assert prepared[0]["entry_producer"] == prepared[3]["entry_producer"]
    return requests


def runtime_source(projector_modules, projected):
    normal = LINK_PREFIX + projected["launch"] + LINK_SUFFIX
    return b"\n".join([*projector_modules.values(), *(projected[name] for name in CLOSURE), normal])


def missing_entry_control(work, source, binary, archive, level):
    run = subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
        "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
        "--extern", f"llmlang_native={archive}", str(source), "-o", str(binary),
    ], cwd=work, capture_output=True, timeout=45)
    assert run.returncode != 0 and b"E0601" in run.stderr, run.stderr.decode(errors="replace")
    assert not binary.exists()
    return {"exit_status": run.returncode, "reason": "E0601 missing main", "rust_sha256": digest(source.read_bytes())}


def measured_generations(work, prepared, entry_requests, requests, receipt):
    isolated = work / "seed-free"
    isolated.mkdir()
    for initial in prepared.values():
        initial["seed"].unlink()
    assert all(not initial["seed"].exists() for initial in prepared.values())

    for level, initial in prepared.items():
        label = f"O{level}"
        level_receipt = receipt["levels"][label]
        stage0_rust = isolated / f"stage0-command-main-{label}.rs"
        stage0_rust.write_bytes(initial["source_modules"].pop("command_main"))
        assert len(initial["source_modules"]) == 18
        expected = digest(stage0_rust.read_bytes())
        assert expected == level_receipt["stage0_compiler_owned_outputs"]["command_main"]["rust_sha256"]
        stage0_rust.unlink()
        assert not stage0_rust.exists()

        incomplete = isolated / f"missing-entry-{label}.rs"
        incomplete.write_bytes(runtime_source(initial["source_modules"], initial["baseline"]))
        failed_link = missing_entry_control(
            isolated, incomplete, incomplete.with_suffix(""), initial["archive"], level,
        )

        producer_source = isolated / f"entry-producer-{label}.rs"
        producer_source.write_bytes(b"\n".join([*initial["entry_producer"].values(), TRANSPORT]))
        producer = producer_source.with_suffix("")
        compile_rust(producer_source, producer, level)
        producer_elf = producer.read_bytes()
        assert producer_elf.startswith(bytes((0x7F,)) + b"ELF")
        producer_hash = digest(producer_elf)

        passes = []
        projected = initial["baseline"]
        runtime_producer = level_receipt["stage0_seed_elf_sha256"]
        for generation in (1, 2):
            outputs = run_cases(producer, entry_requests, cwd=isolated)
            entry_rust = outputs["canonical-entry"]
            assert digest(entry_rust) == expected
            assert not stage0_rust.exists()

            source = isolated / f"compiler-{label}-{generation}.rs"
            source.write_bytes(entry_rust + b"\n" + runtime_source(initial["source_modules"], projected))
            binary = source.with_suffix("")
            compile_rust(source, binary, level, archive=initial["archive"])
            inputs = {
                **{name: {**info, "origin": "stage0"} for name, info
                   in level_receipt["stage0_compiler_owned_outputs"].items() if name != "command_main"},
                "command_main": {"origin": "generated_entry_producer", "rust_sha256": digest(entry_rust),
                                 "producer_elf_sha256": producer_hash},
                **{name: {"origin": "stage0" if generation == 1 else "generation_1",
                          "rust_sha256": digest(projected[name]), "producer_elf_sha256": runtime_producer}
                   for name in RUNTIME},
            }
            projected = run_cases(binary, requests, cwd=isolated)
            assert projected == initial["baseline"]
            for name, (data, status) in compiler_inputs().items():
                assert kernel(binary, data, status=status) == initial["frames"][name], name
            run_rust(isolated, kernel(binary, projected["call"]), EXAMPLES)
            binary_elf = binary.read_bytes()
            assert binary_elf.startswith(bytes((0x7F,)) + b"ELF")
            runtime_producer = digest(binary_elf)
            passes.append({
                "generation": generation,
                "executed_compiler_elf_sha256": runtime_producer,
                "assembled_compiler_rust_sha256": digest(source.read_bytes()),
                "compiler_owned_inputs": inputs,
                "regenerated_runtime": {name: {"rust_sha256": digest(projected[name]),
                                                "producer_elf_sha256": runtime_producer}
                                        for name in RUNTIME},
                "matched_projections": len(requests),
                "matched_compiler_frames": len(initial["frames"]),
            })
            binary.unlink()

        level_receipt.update({
            "native_seed_executables_removed": len(prepared),
            "stage0_command_entry_removed": True,
            "missing_entry_link_control": failed_link,
            "before_after": {
                "command_main": {"before": "stage0", "after": "generated_entry_producer"},
                "other_launcher_projector_modules": {"before": "stage0", "after": "stage0"},
                "launcher_modules_carried_from_stage0": {
                    "before": len(initial["source_modules"]) + 1, "after": len(initial["source_modules"]),
                },
            },
            "entry_producer": {
                "executed_elf_sha256": producer_hash,
                "assembled_rust_sha256": digest(producer_source.read_bytes()),
                "host_transport_sha256": digest(TRANSPORT),
                "entry_rust_sha256": expected,
                "cases": {name: {"status": status, "argv": argv, "stdin_sha256": digest(data)}
                          for name, argv, data, status in entry_requests},
            },
            "passes": passes,
        })
        print(f"{label}: 19→18 Stage 0 launcher modules, missing entry rejected, "
              f"two regenerated-entry passes matched {len(requests)} projections and "
              f"{len(initial['frames'])} compiler frames", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("reader_checkout", type=Path)
    parser.add_argument("--receipt", type=Path, help="write the verified execution receipt as JSON")
    args = parser.parse_args()
    reader = args.reader_checkout.resolve()
    observer_factory = runpy.run_path(
        str(reader / "draft/build/server/tests/bootstrap_spg_framing_e2e.py")
    )["make_byte_observer"]

    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        parent = extract_parent(work)
        try:
            with server(args.server.resolve(), work / "state") as client:
                packages = {
                    name: client.call("import_package", {"path": str(PACKAGES / name)})
                    for name in ("builtin", "syscalls", "darwin_io", "stdlib", "bootstrap_scalar")
                }
                prior = client.call("import_package", {"path": str(parent)})
                provider = client.call("import_package", {"path": str(Path(__file__).resolve().parent / "fixtures/bootstrap_scalar_stdio")})
                reader_snapshot = client.call("import_package", {
                    "path": str(reader / "draft/packages/bootstrap_spg_framing"),
                })
                observer = observer_factory(client, reader_snapshot)
                prepared, requests, receipt = first_generation(
                    client, observer, packages, provider, parent, prior["snapshot_id"],
                )
                entry_requests = prepare_producer(
                    client, observer, packages, parent, prior["snapshot_id"], prepared, receipt,
                )
                receipt["reader_snapshot"] = reader_snapshot["snapshot_id"]
                receipt["rustc_version"] = subprocess.check_output(
                    [os.environ.get("RUSTC", "rustc"), "--version"], text=True,
                ).strip()
        finally:
            shutdown_suite_daemons()
        measured_generations(work, prepared, entry_requests, requests, receipt)
    if args.receipt is not None:
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print("bootstrap_scalar_recursive_entry_e2e: passed")


if __name__ == "__main__":
    main()
