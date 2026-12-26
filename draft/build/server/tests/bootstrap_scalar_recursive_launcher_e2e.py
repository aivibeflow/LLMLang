"""Project the actual source-command launcher and let it rebuild its runtime."""

import argparse
import io
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import tarfile
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans, observe
from bootstrap_scalar_e2e import PACKAGES, kernel, run_rust
from bootstrap_scalar_lsc_e2e import EXAMPLES, publish_llmlang_reference
from bootstrap_scalar_own_frame_loop_e2e import emit
from bootstrap_scalar_own_guard_e2e import rows
from bootstrap_scalar_own_launch_e2e import (
    LAUNCH, TARGET, assert_stdio_bindings, compiler_inputs, signature_row,
)
from bootstrap_scalar_own_validator_e2e import SIGNATURES, observe_functions
from bootstrap_scalar_recursive_emitter_e2e import EMITTER, PROJECTOR, compile_rust, digest, pins
from bootstrap_scalar_recursive_validator_e2e import CLOSURE, VALIDATOR_PROJECTORS, cases, pick, run_cases
from mcp_e2e import server, shutdown_suite_daemons


PARENT = "c8298b23db9e15d996271d31e2bd8bbd71ef6526"
COMMAND_MAIN = "b1deebc6be8ed05309aa9b255bc7189d03c77e638605d46f1c622f37aa29db37"
LAUNCH_PROJECTORS = {
    **VALIDATOR_PROJECTORS,
    "launch_projector": "d5f79482",
    "project_call": "64e3911b",
    "parse_caller": "407de300",
    "parse_helper": "a1109f16",
    "operator": "8b99b6db",
}
RUNTIME = (*CLOSURE, "launch")
LINK_PREFIX = b"#[allow(dead_code)] mod normal_launch { use super::{emit, validate};\n"
LINK_SUFFIX = b"\npub(super) fn execute() -> u8 { run_frame() }\n}\n"


def extract_parent(work):
    parent = work / "parent"
    archive = subprocess.check_output(
        ["git", "archive", PARENT, "draft/packages/bootstrap_scalar"],
        cwd=PACKAGES.parent.parent,
    )
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:") as source:
        source.extractall(parent, filter="data")
    return parent / "draft" / "packages" / "bootstrap_scalar"


def projection_cases(client, observer, observed, identities, deps, stdio):
    requests = cases(observed, identities, deps)
    launch = ("project-launch", *identities["launch"], stdio)
    invalid_stdio = corrupt_hash(stdio.encode(), 0).decode()
    span = ("project-frame", *identities["span"], *identities["offset"][:2], *identities["read"][:2])
    call_fixture = publish_llmlang_reference(client)
    path = Path(call_fixture["package_path"])
    call_rows = observe(observer, path, "functions") + observe(observer, path, "function_signatures")
    fields = field_spans(call_rows)
    caller, = (field for field in (fields[1], fields[7]) if b"call" in call_rows[field])
    call_pin = re.search(rb'"[0-9a-f]{64}"', call_rows[caller])
    assert call_pin is not None
    requests += [
        ("launch", launch, observed["launch"], 0),
        ("launch-wrong-provider", (*launch[:-1], invalid_stdio), observed["launch"], 1),
        ("launch-truncated", launch, observed["launch"][:-1], 1),
        ("frame", span, observed["span"], 0),
        ("guard", ("project-guard", *identities["capacity"]), observed["capacity"], 0),
        ("call", ("project-call",), call_rows, 0),
        ("call-bad-target", ("project-call",), corrupt_hash(call_rows, caller.start + call_pin.start() + 1), 1),
        ("call-truncated", ("project-call",), call_rows[:-1], 1),
        ("unknown-mode", ("not-a-source-command",), b"", 1),
    ]
    return requests


def first_generation(client, observer, packages, provider, parent, parent_snapshot):
    snapshot = packages["bootstrap_scalar"]["snapshot_id"]
    functions = rows(client, snapshot, "functions")
    old_entry = signature_row(client, parent_snapshot, "(args: LaunchArgs) -> ExitStatus")
    assert old_entry["implHash"] == COMMAND_MAIN
    assert old_entry["arch"] == "x86_64" and old_entry["os"] == "linux"
    launch = signature_row(client, snapshot, LAUNCH)
    deps = tuple(packages[name]["snapshot_id"] for name in ("builtin", "stdlib"))
    identities = {
        **{name: pins(signature_row(client, snapshot, sig)) for name, sig in SIGNATURES.items()},
        **{name: pins(pick(functions, prefix)) for name, prefix in LAUNCH_PROJECTORS.items()},
        "field_end": pins(pick(functions, PROJECTOR["field_end"])),
        "emitter_projector": pins(pick(functions, PROJECTOR["emitter_projector"])),
        "emit": pins(pick(functions, EMITTER)),
        "launch": pins(launch),
    }
    assert identities["launch_projector"][0] in functions[identities["row_projector"][0]]["canonicalBody"]
    assert identities["row_projector"][0] in old_entry["canonicalBody"]
    assert identities["project_call"][0] in old_entry["canonicalBody"]
    observed = observe_functions(observer, PACKAGES / "bootstrap_scalar", identities)
    entry = observe_functions(observer, parent, {"command_main": pins(old_entry)})["command_main"]
    observed["command_main"] = entry
    identities["command_main"] = pins(old_entry)

    requests = projection_cases(client, observer, observed, identities, deps, provider["snapshot_id"])
    symbols = assert_stdio_bindings(
        client, provider["snapshot_id"], packages["stdlib"]["snapshot_id"], snapshot, launch["implHash"],
    )
    receipt = {
        "parent_commit": PARENT,
        "parent_snapshot": parent_snapshot,
        "seed_snapshot": snapshot,
        "stdio_snapshot": provider["snapshot_id"],
        "dependencies": dict(zip(("builtin", "stdlib"), deps)),
        "source_rows": {
            name: {"implementation": pin[0], "contract": pin[1], "signature": pin[2],
                   "framed_row_sha256": digest(observed[name])}
            for name, pin in identities.items()
        },
        "levels": {},
    }
    prepared = {}
    for optimize in (False, True):
        level = 3 if optimize else 0
        seed = client.call("build_package", {"snapshot_id": snapshot, "target": TARGET, "optimize": optimize})
        artifact = Path(seed["artifact"])
        archive = client.call("build_package", {
            "snapshot_id": provider["snapshot_id"], "target": TARGET, "optimize": optimize,
        })
        assert archive["exports"] == symbols
        modules = {
            name: emit(artifact, "project-launcher-projector", identities[name] + deps, observed[name])
            for name in (*LAUNCH_PROJECTORS, "command_main")
        }
        for name in ("field_end", "emitter_projector"):
            modules[name] = emit(artifact, "project-projector", identities[name] + deps, observed[name])
        body = field_spans(entry)[1]
        changed = entry[body].replace(b"project-projector", b"project_projector", 1)
        assert changed != entry[body]
        emit(artifact, "project-launcher-projector", identities["command_main"] + deps,
             entry[:body.start] + changed + entry[body.stop:], status=1)
        for symbol in symbols.values():
            assert re.search(rb"llmlang_native::" + symbol.encode() + rb"\s*\(", modules["command_main"])

        prepared[level] = {
            "seed": artifact, "archive": Path(archive["artifact"]),
            "source_modules": modules,
            "baseline": run_cases(artifact, requests),
            "stage0_only": ("stage0-only-command", ("project-projector", *identities["field_end"], *deps),
                            observed["field_end"], 1),
            "frames": {name: kernel(artifact, data, status=status)
                       for name, (data, status) in compiler_inputs().items()},
        }
        seed_elf = artifact.read_bytes()
        assert seed_elf.startswith(bytes((0x7F,)) + b"ELF")
        seed_hash = digest(seed_elf)
        receipt["levels"][f"O{level}"] = {
            "stage0_seed_elf_sha256": seed_hash,
            "stage0_compiler_owned_outputs": {
                name: {
                    "rust_sha256": digest(module), "producer_elf_sha256": seed_hash,
                    "command": "project-projector" if name in ("field_end", "emitter_projector")
                    else "project-launcher-projector",
                }
                for name, module in modules.items()
            },
            "host_link_inputs": {
                "stdio_archive_sha256": digest(Path(archive["artifact"]).read_bytes()),
                "link_capsule_sha256": digest(LINK_PREFIX + LINK_SUFFIX),
                "target": "x86_64-unknown-linux-gnu",
            },
        }

    assert prepared[0]["source_modules"] == prepared[3]["source_modules"]
    assert prepared[0]["baseline"] == prepared[3]["baseline"]
    return prepared, requests, receipt


def run_generations(work, prepared, requests, receipt):
    measured = work / "seed-free"
    measured.mkdir()
    for initial in prepared.values():
        initial["seed"].unlink()
    assert all(not initial["seed"].exists() for initial in prepared.values())

    for level, initial in prepared.items():
        label = f"O{level}"
        results = initial["baseline"]
        passes = []
        level_receipt = receipt["levels"][label]
        input_elf = level_receipt["stage0_seed_elf_sha256"]
        initial_origins = level_receipt["stage0_compiler_owned_outputs"]
        for generation in (1, 2):
            # Isolate the existing no-argument launch module so its internal
            # main symbol never conflicts with the projected command entry.
            normal = LINK_PREFIX + results["launch"] + LINK_SUFFIX
            origin = "stage0" if generation == 1 else "generation_1"
            compiler_inputs_by_component = {
                **{name: {**data, "origin": "stage0"} for name, data in initial_origins.items()},
                **{name: {"origin": origin, "producer_elf_sha256": input_elf,
                          "rust_sha256": digest(results[name])} for name in RUNTIME},
            }
            source = measured / f"compiler-{label}-pass-{generation}.rs"
            source.write_bytes(b"\n".join([
                *initial["source_modules"].values(), *(results[name] for name in CLOSURE), normal,
            ]))
            binary = source.with_suffix("")
            compile_rust(source, binary, level, archive=initial["archive"])
            results = run_cases(binary, requests, cwd=measured)
            assert results == initial["baseline"]
            stage0_only = run_cases(binary, [initial["stage0_only"]], cwd=measured)
            assert stage0_only["stage0-only-command"] == b""
            for name, (data, status) in compiler_inputs().items():
                assert kernel(binary, data, status=status) == initial["frames"][name], name
            # Consume the rebuilt call projector's actual output as a compiler input.
            emitted = kernel(binary, results["call"])
            run_rust(measured, emitted, EXAMPLES)

            executable = binary.read_bytes()
            assert executable.startswith(bytes((0x7F,)) + b"ELF")
            input_elf = digest(executable)
            passes.append({
                "executable": binary.name,
                "executed_elf_sha256": input_elf,
                "assembled_rust_sha256": digest(source.read_bytes()),
                "compiler_owned_inputs": compiler_inputs_by_component,
                "compiler_owned_outputs": {
                    name: {"rust_sha256": digest(results[name]), "producer_elf_sha256": input_elf}
                    for name in RUNTIME
                },
                "matching_compiler_frames": len(initial["frames"]),
                "stage0_only_command_exit_status": initial["stage0_only"][3],
            })
            binary.unlink()
        receipt["levels"][label].update({
            "native_seed_executables_removed": len(prepared),
            "passes": passes,
            "projections": {
                name: {"exit_status": status, "argv": argv, "stdin_sha256": digest(data),
                       "stdout_sha256": digest(results[name])}
                for name, argv, data, status in requests
            },
        })
        print(f"{label}: two source-launcher passes matched {len(requests)} projections and "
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
                assert prior["snapshot_id"] == json.loads((parent / "package.json").read_text())["snapshot_id"]
                provider = client.call("import_package", {"path": str(Path(__file__).resolve().parent / "fixtures/bootstrap_scalar_stdio")})
                reader_snapshot = client.call("import_package", {
                    "path": str(reader / "draft/packages/bootstrap_spg_framing"),
                })
                observer = observer_factory(client, reader_snapshot)
                prepared, requests, receipt = first_generation(
                    client, observer, packages, provider, parent, prior["snapshot_id"],
                )
                receipt["reader_snapshot"] = reader_snapshot["snapshot_id"]
                receipt["rustc_version"] = subprocess.check_output(
                    [os.environ.get("RUSTC", "rustc"), "--version"], text=True,
                ).strip()
        finally:
            shutdown_suite_daemons()
        run_generations(work, prepared, requests, receipt)
    if args.receipt is not None:
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print("bootstrap_scalar_recursive_launcher_e2e: passed")


if __name__ == "__main__":
    main()
