"""Regenerate the validator closure twice after retiring both native seeds."""

import argparse
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans
from bootstrap_scalar_e2e import PACKAGES, kernel, run_rust
from bootstrap_scalar_own_frame_loop_e2e import emit
from bootstrap_scalar_own_guard_e2e import rows
from bootstrap_scalar_own_launch_e2e import LAUNCH, TARGET, assert_stdio_bindings, compiler_inputs, signature_row
from bootstrap_scalar_own_validator_e2e import SIGNATURES, observe_functions
from bootstrap_scalar_recursive_emitter_e2e import EMITTER, PROJECTOR, compile_rust, digest, pins
from mcp_e2e import server, shutdown_suite_daemons


VALIDATOR_PROJECTORS = {
    "row_projector": PROJECTOR["row_projector"],
    "validator_emitter": "460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db",
    "frame_emitter": "b4baed71",
    "token": "5dad9395",
    "quoted": "80565129",
    "read_i32": "cf609c00",
    "parse_guard": "dbde2abe",
    "project_offset": "e9b8e772",
    "project_read": "085319a7",
    "link_helper": "71620684",
    "name_source": "747fc026",
}
CLOSURE = ("capacity", "offset", "read", "span", "validate", "emit")

# Mode selection and byte transport are the only handwritten Rust. The
# row checks, instruction framing, link names, and Rust emission come
# from the projected LLMLang functions selected through indexed rows.
TRANSPORT = b"""
use std::io::{Read, Write};
use std::os::unix::ffi::OsStringExt;

fn main() -> std::process::ExitCode {
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(OsStringExt::into_vec).collect();
    let (source_mode, argc, limit) = match args.first().map(Vec::as_slice) {
        Some(b"project-helper") => (0, 4, 1285),
        Some(b"project-span-helper") => (1, 8, 1285),
        Some(b"project-validator") => (2, 12, 8193),
        Some(b"project-emitter") => (3, 6, 12289),
        _ => return 1.into(),
    };
    if args.len() != argc || args[4..].iter().any(|pin| pin.len() != 64) {
        return 1.into();
    }

    let mut input = Vec::new();
    if std::io::stdin().take(limit).read_to_end(&mut input).is_err() {
        return 2.into();
    }
    if input.len() == limit as usize {
        return 1.into();
    }

    let links = args[4..].concat();
    let projected = project_row(&input, &args[1], &args[2], &args[3], source_mode, &links);
    let output = match source_mode {
        0 => link_helper(&projected, &args[1], &args[2]),
        1 => name_source(&projected, &args[1], &args[2]),
        _ => projected,
    };
    if output.is_empty() {
        return 1.into();
    }
    if std::io::stdout().write_all(&output).is_err() {
        return 2.into();
    }
    0.into()
}
"""


def pick(functions, prefix):
    row, = (item for key, item in functions.items() if key.startswith(prefix))
    return row


def cases(observed, identities, deps):
    validator_links = sum((identities[name][:2] for name in ("capacity", "span", "offset", "read")), ())
    calls = {
        **{name: ("project-helper", *identities[name]) for name in ("capacity", "offset", "read")},
        "span": ("project-span-helper", *identities["span"], *identities["offset"][:2], *identities["read"][:2]),
        "validate": ("project-validator", *identities["validate"], *validator_links),
        "emit": ("project-emitter", *identities["emit"], *deps),
    }
    requests = [(name, calls[name], observed[name], 0) for name in CLOSURE]
    for name in CLOSURE:
        tampered = list(calls[name])
        changed = 4 if len(tampered) > 4 else 2
        tampered[changed] = corrupt_hash(tampered[changed].encode(), 0).decode()
        requests.append((name + "-wrong-pin", tampered, observed[name], 1))
    validator = observed["validate"]
    span = field_spans(validator)[1]
    original = validator[span]
    changed = original.replace(b"first < index", b"first > index", 1)
    assert original != changed
    requests += [
        ("validator-altered-source", calls["validate"], validator[:span.start] + changed + validator[span.stop:], 1),
        ("validator-truncated-row", calls["validate"], validator[:-1], 1),
        ("span-invalid-length", calls["span"], b"\xff\xff\xff\xff" + observed["span"][4:], 1),
    ]
    return requests


def run_cases(executable, requests, *, cwd=None):
    outputs = {}
    for name, argv, data, status in requests:
        proc = subprocess.run(
            [executable, *argv], input=data, capture_output=True, timeout=10, cwd=cwd,
            env={"LC_ALL": "C"} if cwd is not None else None,
        )
        assert (proc.returncode, proc.stderr) == (status, b""), (name, proc)
        assert bool(proc.stdout) == (status == 0), (name, proc)
        outputs[name] = proc.stdout
    return outputs


def initial_generation(client, observer, packages, provider):
    core = PACKAGES / "bootstrap_scalar"
    snapshot = packages["bootstrap_scalar"]["snapshot_id"]
    functions = rows(client, snapshot, "functions")
    deps = tuple(packages[name]["snapshot_id"] for name in ("builtin", "stdlib"))
    launch = signature_row(client, snapshot, LAUNCH)
    identities = {
        **{name: pins(signature_row(client, snapshot, sig)) for name, sig in SIGNATURES.items()},
        **{name: pins(pick(functions, prefix)) for name, prefix in VALIDATOR_PROJECTORS.items()},
        "field_end": pins(pick(functions, PROJECTOR["field_end"])),
        "emitter_projector": pins(pick(functions, PROJECTOR["emitter_projector"])),
        "emit": pins(pick(functions, EMITTER)),
        "launch": pins(launch),
    }
    row_projector = functions[identities["row_projector"][0]]["canonicalBody"]
    for name in ("field_end", "frame_emitter", "validator_emitter", "emitter_projector",
                 "parse_guard", "project_offset", "project_read"):
        assert identities[name][0] in row_projector
    for name in ("link_helper", "name_source"):
        assert identities[name][0] in signature_row(client, snapshot, "(args: LaunchArgs) -> ExitStatus")["canonicalBody"]

    observed = observe_functions(observer, core, identities)
    requests = cases(observed, identities, deps)
    symbols = assert_stdio_bindings(
        client, provider["snapshot_id"], packages["stdlib"]["snapshot_id"], snapshot, launch["implHash"],
    )
    receipt = {
        "kernel_snapshot": snapshot,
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
        projectors = {
            name: emit(artifact, "project-validator-projector", identities[name] + deps, observed[name])
            for name in VALIDATOR_PROJECTORS
        }
        for name in ("field_end", "emitter_projector"):
            projectors[name] = emit(artifact, "project-projector", identities[name] + deps, observed[name])
        emit(artifact, "project-validator-projector", identities["validate"] + deps,
             observed["validate"], status=1)
        # A seed compiler may only specialize the unchanged actual projector.
        guard = observed["row_projector"]
        span = field_spans(guard)[1]
        body = guard[span]
        changed = body.replace(b"if source_mode == 4", b"if source_mode == 5", 1)
        assert changed != body
        emit(artifact, "project-validator-projector", identities["row_projector"] + deps,
             guard[:span.start] + changed + guard[span.stop:], status=1)

        prepared[level] = {
            "seed": artifact, "archive": Path(archive["artifact"]),
            "projector_modules": [*projectors.values(), TRANSPORT],
            "baseline": run_cases(artifact, requests),
            "launcher": emit(artifact, "project-launch", identities["launch"] + (provider["snapshot_id"],),
                             observed["launch"]),
            "frames": {name: kernel(artifact, data, status=status)
                       for name, (data, status) in compiler_inputs().items()},
        }
        receipt["levels"][f"O{level}"] = {
            "initial_seed_sha256": digest(artifact.read_bytes()),
            "projector_source_sha256": {name: digest(module) for name, module in projectors.items()},
            "transport_sha256": digest(TRANSPORT),
        }

    assert prepared[0]["projector_modules"] == prepared[3]["projector_modules"]
    assert prepared[0]["baseline"] == prepared[3]["baseline"]
    return prepared, requests, receipt


def run_projected_generations(work, prepared, requests, receipt):
    measured = work / "seed-free"
    measured.mkdir()
    for initial in prepared.values():
        initial["seed"].unlink()
    assert all(not initial["seed"].exists() for initial in prepared.values())

    for level, initial in prepared.items():
        label = f"O{level}"
        results = initial["baseline"]
        passes = []
        for generation in (1, 2):
            # Stage 0 supplies the initial runtime compiler; the second
            # projector instead links the first projected validator closure.
            path = measured / f"projector-{label}-{generation}.rs"
            path.write_bytes(b"\n".join([*initial["projector_modules"], *(results[name] for name in CLOSURE)]))
            executable = path.with_suffix("")
            compile_rust(path, executable, level)
            results = run_cases(executable, requests, cwd=measured)
            assert results == initial["baseline"]
            passes.append({
                "executable": executable.name,
                "executable_sha256": digest(executable.read_bytes()),
                "source_sha256": digest(path.read_bytes()),
                "validator_runtime": "stage0_projection" if generation == 1 else "generation_1_projection",
            })
            executable.unlink()

        source = measured / f"compiler-{label}.rs"
        source.write_bytes(b"\n".join([initial["launcher"], *(results[name] for name in CLOSURE)]))
        compiler = source.with_suffix("")
        compile_rust(source, compiler, level, archive=initial["archive"])
        for name, (data, status) in compiler_inputs().items():
            assert kernel(compiler, data, status=status) == initial["frames"][name], name
        module = compiler_inputs()["LSC module with exact local target"][0]
        run_rust(measured, kernel(compiler, module), b"assert_eq!(scalar(), Some(17));")

        receipt["levels"][label].update({
            "native_seed_executables_removed": len(prepared),
            "projector_passes": passes,
            "projections": {
                name: {"exit_status": status, "argv": argv, "stdin_sha256": digest(data),
                       "stdout_sha256": digest(results[name])}
                for name, argv, data, status in requests
            },
            "linked_stdio_archive_sha256": digest(initial["archive"].read_bytes()),
            "compiler_sha256": digest(compiler.read_bytes()),
            "matching_compiler_frames": len(initial["frames"]),
        })
        print(f"{label}: two seed-free passes each matched {len(requests)} projections, "
              f"and {len(initial['frames'])} compiler frames matched", flush=True)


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
        try:
            with server(args.server.resolve(), work / "state") as client:
                packages = {
                    name: client.call("import_package", {"path": str(PACKAGES / name)})
                    for name in ("builtin", "syscalls", "darwin_io", "stdlib", "bootstrap_scalar")
                }
                provider = client.call("import_package", {"path": str(Path(__file__).resolve().parent / "fixtures/bootstrap_scalar_stdio")})
                reader_snapshot = client.call("import_package", {
                    "path": str(reader / "draft/packages/bootstrap_spg_framing"),
                })
                observer = observer_factory(client, reader_snapshot)
                prepared, requests, receipt = initial_generation(client, observer, packages, provider)
                receipt["reader_snapshot"] = reader_snapshot["snapshot_id"]
                receipt["rustc_version"] = subprocess.check_output(
                    [os.environ.get("RUSTC", "rustc"), "--version"], text=True,
                ).strip()
        finally:
            shutdown_suite_daemons()
        run_projected_generations(work, prepared, requests, receipt)
    if args.receipt is not None:
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print("bootstrap_scalar_recursive_validator_e2e: passed")


if __name__ == "__main__":
    main()
