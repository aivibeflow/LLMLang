"""Rebuild the emitter through a projected SPG projector and use it in the compiler."""

import argparse
import hashlib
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
from bootstrap_scalar_own_validator_e2e import SIGNATURES, observe_functions, project_validator_closure
from mcp_e2e import server, shutdown_suite_daemons


# These are the actual three functions on the parent's source projection path.
PROJECTOR = {
    "field_end": "d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc",
    "row_projector": "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5",
    "emitter_projector": "abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338",
}
EMITTER = "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"

# The transport has no SPG parsing, pin selection, or compiler logic.
TRANSPORT = b"""
use std::io::{Read, Write};
use std::os::unix::ffi::OsStringExt;

fn main() -> std::process::ExitCode {
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(OsStringExt::into_vec).collect();
    if args.len() != 6 || args[0] != b"project-emitter" {
        return 1.into();
    }
    let mut input = Vec::new();
    if std::io::stdin().take(12289).read_to_end(&mut input).is_err() {
        return 2.into();
    }
    if input.len() == 12289 {
        return 1.into();
    }
    let mut dependencies = args[4].clone();
    dependencies.extend_from_slice(&args[5]);
    if args[4].len() != 64 || args[5].len() != 64 {
        return 1.into();
    }
    let output = project_emitter_row(&input, &args[1], &args[2], &args[3], &dependencies);
    if output.is_empty() {
        return 1.into();
    }
    if std::io::stdout().write_all(&output).is_err() {
        return 2.into();
    }
    0.into()
}
"""


def digest(data):
    return hashlib.sha256(data).hexdigest()


def pins(row):
    return (row["implHash"], row["providedContractHash"], row["functionSignatureHash"])


def make_cases(input_bytes, args):
    cases = [("canonical", input_bytes, args, 0)]
    for index, identity in enumerate(args):
        changed = list(args)
        changed[index] = corrupt_hash(identity.encode(), 0).decode()
        cases.append((f"wrong-pin-{index}", input_bytes, changed, 1))
    body = field_spans(input_bytes)[1]
    modified = input_bytes[body].replace(b"0123456789abcdef", b"0123456789abcde0", 1)
    assert modified != input_bytes[body]
    cases += [
        ("changed-body", input_bytes[:body.start] + modified + input_bytes[body.stop:], args, 1),
        ("truncated", input_bytes[:-1], args, 1),
        ("trailing-byte", input_bytes + b"\0", args, 1),
        ("invalid-first-field-length", b"\xff\xff\xff\xff" + input_bytes[4:], args, 1),
        ("over-limit", input_bytes.ljust(12289, b"\0"), args, 1),
    ]
    return cases


def compare_inputs(executable, cases, *, private_dir=None):
    results = {}
    for name, source, args, status in cases:
        result = subprocess.run(
            [executable, "project-emitter", *args],
            input=source, capture_output=True, timeout=10,
            cwd=private_dir, env={"LC_ALL": "C"} if private_dir is not None else None,
        )
        assert result.returncode == status and not result.stderr, (name, result)
        assert bool(result.stdout) == (status == 0), (name, result)
        results[name] = result.stdout
    return results


def compile_rust(source, executable, level, *, archive=None):
    args = [
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
        "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
    ]
    if archive is not None:
        args += ["--extern", f"llmlang_native={archive}"]
    subprocess.run([*args, str(source), "-o", str(executable)], check=True, timeout=45)


def first_generation(client, observer, imported, provider, core_package):
    deps = tuple(imported[name]["snapshot_id"] for name in ("builtin", "stdlib"))
    snapshot = imported["bootstrap_scalar"]["snapshot_id"]
    functions = rows(client, snapshot, "functions")
    launch = signature_row(client, snapshot, LAUNCH)
    identities = {
        **{name: pins(signature_row(client, snapshot, signature)) for name, signature in SIGNATURES.items()},
        **{name: pins(functions[implementation]) for name, implementation in PROJECTOR.items()},
        "emit": pins(functions[EMITTER]),
        "launch": pins(launch),
    }
    canonical = observe_functions(observer, core_package, identities)
    # The fixed guard is part of the live seed path, not an unused lookalike.
    assert PROJECTOR["field_end"] in functions[PROJECTOR["row_projector"]]["canonicalBody"]
    assert PROJECTOR["emitter_projector"] in functions[PROJECTOR["row_projector"]]["canonicalBody"]
    assert EMITTER in functions[PROJECTOR["row_projector"]]["canonicalBody"]
    entry = signature_row(client, snapshot, "(args: LaunchArgs) -> ExitStatus")
    assert PROJECTOR["row_projector"] in entry["canonicalBody"]
    symbols = assert_stdio_bindings(
        client, provider["snapshot_id"], imported["stdlib"]["snapshot_id"], snapshot, launch["implHash"],
    )

    receipt = {
        "kernel_snapshot": snapshot,
        "stdio_snapshot": provider["snapshot_id"],
        "dependencies": dict(zip(("builtin", "stdlib"), deps)),
        "source_rows": {
            name: {"implementation": pin[0], "contract": pin[1], "signature": pin[2],
                   "framed_row_sha256": digest(canonical[name])}
            for name, pin in identities.items()
        },
        "source_projection_calls": {
            "project-emitter": ["row_projector", "field_end", "emitter_projector"],
        },
        "levels": {},
    }
    scenarios = make_cases(canonical["emit"], identities["emit"] + deps)
    preparatory = {}
    for optimize in (False, True):
        level = 3 if optimize else 0
        seed = client.call("build_package", {"snapshot_id": snapshot, "target": TARGET, "optimize": optimize})
        artifact = Path(seed["artifact"])
        archive = client.call("build_package", {
            "snapshot_id": provider["snapshot_id"], "target": TARGET, "optimize": optimize,
        })
        assert archive["exports"] == symbols
        projectors = {
            name: emit(artifact, "project-projector", identities[name] + deps, canonical[name])
            for name in PROJECTOR
        }
        reject_initial_changes(artifact, canonical, identities, deps)
        programs = compare_inputs(artifact, scenarios)
        modules, validator, _ = project_validator_closure(artifact, identities, canonical)
        launch_rs = emit(artifact, "project-launch", identities["launch"] + (provider["snapshot_id"],),
                         canonical["launch"])
        frames = {
            name: kernel(artifact, frame, status=status)
            for name, (frame, status) in compiler_inputs().items()
        }
        preparatory[level] = {
            "archive": Path(archive["artifact"]), "seed": artifact,
            "projector": b"\n".join(projectors.values()) + TRANSPORT,
            "compiler_modules": [*modules, validator, launch_rs],
            "reference_projections": programs, "reference_frames": frames,
        }
        receipt["levels"][f"O{level}"] = {
            "native_seed_sha256": digest(artifact.read_bytes()),
            "projector_module_sha256": {name: digest(data) for name, data in projectors.items()},
            "transport_sha256": digest(TRANSPORT),
        }

    assert preparatory[0]["projector"] == preparatory[3]["projector"]
    assert preparatory[0]["reference_projections"] == preparatory[3]["reference_projections"]
    return preparatory, scenarios, receipt


def reject_initial_changes(seed, canonical, identities, deps):
    # An unsupported branch is still part of the exact guard body identity.
    data = canonical["row_projector"]
    body = field_spans(data)[1]
    original = data[body]
    changed = original.replace(b"if source_mode == 2", b"if source_mode == 1", 1)
    assert changed != original
    data = data[:body.start] + changed + data[body.stop:]
    emit(seed, "project-projector", identities["row_projector"] + deps, data, status=1)
    emit(seed, "project-projector", identities["emit"] + deps, canonical["emit"], status=1)


def second_generation(work, prepared, scenarios, receipt):
    isolated = work / "seed-free"
    isolated.mkdir()
    for level in prepared:
        prepared[level]["seed"].unlink()
    assert all(not prepared[level]["seed"].exists() for level in prepared)

    for level, files in prepared.items():
        key = f"O{level}"
        projector_source = isolated / f"projector-{key}.rs"
        projector_source.write_bytes(files["projector"])
        projector = isolated / f"projector-{key}"
        compile_rust(projector_source, projector, level)
        projected = compare_inputs(projector, scenarios, private_dir=isolated)
        assert projected == files["reference_projections"]

        compiler_source = isolated / f"compiler-{key}.rs"
        compiler_source.write_bytes(b"\n".join([*files["compiler_modules"], projected["canonical"]]))
        compiler = isolated / f"compiler-{key}"
        compile_rust(compiler_source, compiler, level, archive=files["archive"])
        for name, (frame, status) in compiler_inputs().items():
            assert kernel(compiler, frame, status=status) == files["reference_frames"][name], name
        module = compiler_inputs()["LSC module with exact local target"][0]
        run_rust(isolated, kernel(compiler, module), b"assert_eq!(scalar(), Some(17));")

        receipt["levels"][key].update({
            "seed_executables_removed_before_projection": True,
            "executed_projector_path": projector.name,
            "executed_projector_sha256": digest(projector.read_bytes()),
            "linked_native_projector_archive": None,
            "projected_compiler_sha256": digest(compiler.read_bytes()),
            "linked_stdio_archive_sha256": digest(files["archive"].read_bytes()),
            "projections": {
                name: {"result_status": status, "stdin_sha256": digest(stdin),
                       "stdout_sha256": digest(projected[name]), "argv": ["project-emitter", *argv]}
                for name, stdin, argv, status in scenarios
            },
            "matching_compiler_frames": len(files["reference_frames"]),
        })
        print(f"{key}: {len(scenarios)} seed-free projections and "
              f"{len(files['reference_frames'])} rebuilt compiler frames matched", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("reader_checkout", type=Path)
    parser.add_argument("--receipt", type=Path, help="write the verified execution receipt as JSON")
    args = parser.parse_args()
    reader = args.reader_checkout.resolve()
    make_observer = runpy.run_path(
        str(reader / "draft/build/server/tests/bootstrap_spg_framing_e2e.py")
    )["make_byte_observer"]
    core_package = PACKAGES / "bootstrap_scalar"
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        try:
            with server(args.server.resolve(), work / "state") as client:
                imported = {
                    name: client.call("import_package", {"path": str(PACKAGES / name)})
                    for name in ("builtin", "syscalls", "darwin_io", "stdlib", "bootstrap_scalar")
                }
                for name, selection in imported.items():
                    assert selection["snapshot_id"] == json.loads(
                        (PACKAGES / name / "package.json").read_text()
                    )["snapshot_id"]
                provider = client.call("import_package", {"path": str(Path(__file__).resolve().parent / "fixtures/bootstrap_scalar_stdio")})
                reader_snapshot = client.call("import_package", {
                    "path": str(reader / "draft/packages/bootstrap_spg_framing"),
                })
                observer = make_observer(client, reader_snapshot)
                prepared, scenarios, receipt = first_generation(client, observer, imported, provider, core_package)
                receipt["reader_snapshot"] = reader_snapshot["snapshot_id"]
                receipt["rustc_version"] = subprocess.check_output(
                    [os.environ.get("RUSTC", "rustc"), "--version"], text=True,
                ).strip()
        finally:
            shutdown_suite_daemons()
        second_generation(work, prepared, scenarios, receipt)
    if args.receipt is not None:
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print("bootstrap_scalar_recursive_emitter_e2e: passed")


if __name__ == "__main__":
    main()
