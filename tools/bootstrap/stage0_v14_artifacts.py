"""Build the pinned ADR-016 v14 projector inputs with the Rust seed."""

import argparse
import json
from pathlib import Path
import platform
import re
import shlex
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap import seed_suite
from bootstrap.native_provider_proof import archive
from bootstrap_conformance import (
    BootstrapError, RUST_COMMIT, RUST_VERSION, TARGET, Z3_VERSION,
    Run, build_seed_program, check_equal, check_kernel_cases, digest, executable,
    input_files, native_artifact, read_cases, require,
)

REVISIONS = {
    "seed": "5a95f3af4a00548e2e7c38e25a858613a85eacc2",
    "kernel": "f682269b5a4f64608e5ab5c26a2290826429e98e",
    "reader": "ab3a56d392fc9d2b9dda45acbfe714f942fd8108",
}
KERNEL = "bootstrap_scalar"
READER = "bootstrap_spg_framing"
KERNEL_CASES = Path("tools/bootstrap/kernel-cases.json")
SNAPSHOTS = seed_suite.SNAPSHOTS | {
    KERNEL: "fce4c37a84e6e462686aa786e99f33c7ed8bdeb622ea5da561ae46ce282d6e2d",
    READER: "8302356f9ad2aaef195dafa539f385660c2d93cf6d46d38aeedddb0287dd34c3",
}
ENTRY = "97780a27183ca557d43a57d5a957e5306ee8831f4522be2cb389c280a2087182"
FRAME = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
SIGNATURE = "c81df1536bec763ef36b41c3a98ebf61408057bfc6a6a4ad6819998c09c129d5"
STDIO = "8467d0fcc441b3e7a60b61736a57c534afb80b3106d6abaeaa74947af2cd668f"
LAUNCH_FIELDS = "d9d699320a695915700d190b0d24e92dd13cd83a08c9795355600a08b94e9eb4"
LAUNCH_RUST = "d8393fdfcacadcfcf26f572898c925c0851c88156b724d1bf6def3756b05b7f7"


def source_inputs(run, git, checkout):
    status = run.command("checkout-status", git, "-C", checkout, "status", "--porcelain")
    require(not status.stdout, "expected a clean Git checkout")
    paths = {
        "seed": (seed_suite.SEED_MANIFEST.parent, *seed_suite.SEED_SOURCES,
                 KERNEL_CASES, KERNEL_CASES.with_name("ls1"),
                 *(seed_suite.PACKAGES / name for name in seed_suite.DEPENDENCIES)),
        "kernel": (seed_suite.PACKAGES / KERNEL,),
        "reader": (seed_suite.PACKAGES / READER,),
    }
    source = run.root / "source"
    source.mkdir()
    trees = {}
    for name, revision in REVISIONS.items():
        tree = run.command(f"tree-{name}", git, "-C", checkout, "rev-parse",
                           f"{revision}^{{tree}}").stdout.decode().strip()
        archive(run, git, checkout, name, revision, source, paths[name])
        trees[name] = {"revision": revision, "tree": tree,
                       "archive_sha256": digest(run.root / f"archive-{name}.stdout")}
    return source, trees


def configure_compiler(run, rustc, linker, z3):
    # Use the installed compiler directly when its standalone sysroot resolves.
    # A wrapper is only needed for a relocated executable with a different result.
    sysroot = rustc.parent.parent
    compiler = rustc
    observed = run.command("rustc-sysroot", rustc, "--print", "sysroot").stdout.decode().strip()
    if Path(observed).resolve() != sysroot:
        compiler = run.root / "rustc-with-sysroot"
        compiler.write_text("#!/bin/sh\nexec " + shlex.join(
            [str(rustc), "--sysroot", str(sysroot)]) + ' "$@"\n', encoding="utf-8")
        compiler.chmod(0o700)
    run.environment.update({
        "CARGO_INCREMENTAL": "0", "CARGO_PROFILE_DEV_DEBUG": "0",
        "RUSTC_WRAPPER": "", "RUSTC_WORKSPACE_WRAPPER": "", "RUSTC": str(compiler),
        "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER": str(linker), "Z3": str(z3),
    })
    return compiler


def build_seed(run, cargo, manifest, target_dir, jobs):
    require(not (Path(run.environment["CARGO_HOME"]) / "config").exists()
            and not (Path(run.environment["CARGO_HOME"]) / "config.toml").exists(),
            "use a dedicated offline Cargo home without configuration overrides")
    result = run.command(
        "stage0-build", cargo, "build", "--offline", "--locked", "--manifest-path", manifest,
        "--target", TARGET, "--target-dir", target_dir, "--jobs", str(jobs), "--bin",
        "llmlang-stage0", "--message-format=json-render-diagnostics", timeout=1800,
    )
    records = [json.loads(line) for line in result.stdout.splitlines()]
    artifacts = [record for record in records if record.get("reason") == "compiler-artifact"
                 and record.get("manifest_path") == str(manifest)
                 and record.get("target", {}).get("name") == "llmlang-stage0"]
    require(len(artifacts) == 1 and artifacts[0]["executable"],
            "Cargo did not report one Stage 0 executable for the archived manifest")
    seed = run.root / "llmlang-stage0"
    shutil.copy2(artifacts[0]["executable"], seed)
    return seed, {"method": "cargo", "cargo_executable_fresh": artifacts[0]["fresh"]}


def build_kernel(run, seed, bundle, rustc, linker, selection):
    selection.write_text(json.dumps({
        "entry_point": "bootstrap_scalar.main",
        "bindings": [
            {"interface": name, "implementation": implementation, "required_contract": CONTRACT}
            for name, implementation in (("bootstrap_scalar.main", ENTRY),
                                         ("bootstrap_scalar.run_frame", FRAME))
        ],
    }, indent=2) + "\n", encoding="utf-8")
    first = run.root / "kernel.rs"
    replay = run.root / "kernel-reemit.rs"
    for label, path in (("kernel-emit", first), ("kernel-reemit", replay)):
        result = run.command(label, seed, bundle, "--binding-selection", selection)
        require(result.stdout and not result.stderr, f"{label}: expected Rust on stdout")
        path.write_bytes(result.stdout)
    kernel = run.root / "kernel"
    rust_hash = check_equal(first, replay)
    artifact = run.build("link-kernel", rustc, linker, first, kernel)
    return kernel, {"artifact": artifact, "built_by": "stage0", "rust_sha256": rust_hash}


def check_projector_inputs(run, reader, kernel, bundle):
    arguments = (bundle, SNAPSHOTS[KERNEL], KERNEL, FRAME, CONTRACT, SIGNATURE)
    fields = run.command("launch-fields", reader, "bundle-fields", *arguments)
    fields_path = run.root / "launch-fields.bin"
    fields_path.write_bytes(fields.stdout)
    require(not fields.stderr and digest(fields_path) == LAUNCH_FIELDS,
            "reader launch fields differ from the pinned v14 fields")
    wrong = run.command("launch-fields-wrong-snapshot", reader, "bundle-fields", bundle,
                        "0" * 64, *arguments[2:], exit_status=1)
    require(not wrong.stdout and not wrong.stderr, "wrong snapshot emitted output")

    result = run.command("project-launch", kernel, "project-launch", FRAME, CONTRACT,
                         SIGNATURE, STDIO, stdin_path=fields_path)
    launch = run.root / "projected-launch.rs"
    launch.write_bytes(result.stdout)
    require(not result.stderr and digest(launch) == LAUNCH_RUST,
            "projected launch source differs from the pinned v14 output")
    wrong = run.command("project-launch-wrong-stdio", kernel, "project-launch", FRAME,
                        CONTRACT, SIGNATURE, "0" * 64, stdin_path=fields_path, exit_status=1)
    require(not wrong.stdout and not wrong.stderr, "wrong stdio pin emitted output")
    return {path.name: digest(path) for path in (fields_path, launch)}


def elf_receipt(run, readelf, name, binary):
    elf = run.command(f"elf-{name}", readelf, "--file-header", "--program-headers",
                      "--dynamic", "--wide", binary)
    output = elf.stdout.decode("utf-8")
    return native_artifact(binary) | {
        "size": binary.stat().st_size,
        "type": re.search(r"(?m)^\s*Type:\s+(\S+)", output).group(1),
        "interpreter": re.findall(r"Requesting program interpreter: ([^\]]+)", output),
        "needed": re.findall(r"Shared library: \[([^\]]+)\]", output),
    }


def build(args):
    require(platform.system() == "Linux" and platform.machine() == "x86_64", f"requires {TARGET}")
    checkout = args.checkout.resolve(strict=True)
    output = args.output.resolve()
    require(checkout not in output.parents and checkout != output,
            "output must be outside the checkout")
    cargo_home = args.cargo_home.resolve(strict=True)
    target = args.cargo_target.resolve() if args.cargo_target else output / "target"
    require(target != checkout and checkout not in target.parents
            and (output not in target.parents or target == output / "target") and target != output,
            "Cargo target must be separate from the checkout and archived inputs")
    rustc, cargo = (executable(args.toolchain_bin / name) for name in ("rustc", "cargo"))
    linker, z3, git, readelf = map(executable, (args.linker, args.z3, Path("/usr/bin/git"),
                                               Path("/usr/bin/readelf")))
    tool_hashes = {str(path): digest(path) for path in (rustc, cargo, linker, z3, git, readelf)}
    require(tool_hashes[str(linker)] == args.linker_sha256, "linker SHA-256 differs from pin")
    require(tool_hashes[str(z3)] == args.z3_sha256, "Z3 SHA-256 differs from pin")
    cached_seed = None
    if args.cached_seed:
        cached_seed = executable(args.cached_seed)
        require(native_artifact(cached_seed)["sha256"] == args.cached_seed_sha256,
                "cached seed SHA-256 differs from pin")
    run = Run(output, cargo_home)
    rust_version = run.command("rustc-version", rustc, "-vV").stdout.decode().splitlines()
    require({f"release: {RUST_VERSION}", f"commit-hash: {RUST_COMMIT}",
             f"host: {TARGET}"}.issubset(rust_version), f"expected rustc {RUST_VERSION} for {TARGET}")
    cargo_version = run.command("cargo-version", cargo, "--version").stdout.decode().strip()
    require(cargo_version.startswith(f"cargo {RUST_VERSION} "), f"expected Cargo {RUST_VERSION}")
    require(run.command("z3-version", z3, "--version").stdout.decode().strip() == Z3_VERSION,
            f"expected {Z3_VERSION}")

    source, revisions = source_inputs(run, git, checkout)
    kernel_bundle, reader_bundle = (output / f"{name}-bundle" for name in ("kernel", "reader"))
    for package, bundle in ((KERNEL, kernel_bundle), (READER, reader_bundle)):
        seed_suite.write_bundle(bundle, source, package, seed_suite.HOSTED, snapshots=SNAPSHOTS)
    fingerprints = {str(path): input_files(path) for path in (source, kernel_bundle, reader_bundle)}
    compiler = configure_compiler(run, rustc, linker, z3)
    if cached_seed is None:
        seed, seed_build = build_seed(run, cargo, source / seed_suite.SEED_MANIFEST,
                                      target, args.jobs)
    else:
        seed = output / "llmlang-stage0"
        shutil.copy2(cached_seed, seed)
        require(digest(seed) == args.cached_seed_sha256, "cached seed changed during copy")
        seed_build = {"method": "explicit-pinned-seed", "input": str(cached_seed),
                      "sha256": args.cached_seed_sha256}
    selection = output / "bindings.json"
    kernel, kernel_record = build_kernel(run, seed, kernel_bundle, compiler, linker, selection)
    reader, reader_record = build_seed_program(run, seed, reader_bundle, compiler, linker, "reader")
    cases = read_cases(source / KERNEL_CASES, kernel_mode=True)
    frame_results = check_kernel_cases(run, kernel, cases, compiler, linker)
    projector = check_projector_inputs(run, reader, kernel, kernel_bundle)
    for path, hashes in fingerprints.items():
        require(input_files(Path(path)) == hashes, f"input changed during the build: {path}")
    for path, checksum in tool_hashes.items():
        require(digest(Path(path)) == checksum, f"tool changed during the build: {path}")
    executables = {name: elf_receipt(run, readelf, name, path) for name, path in
                   (("seed", seed), ("kernel", kernel), ("reader", reader))}
    receipt = output / "stage0-v14-artifacts.json"
    receipt.write_text(json.dumps({
        "scope": "adr016-stage0-v14-projector-inputs",
        "revisions": revisions, "source_files": fingerprints,
        "binding_selection_sha256": digest(selection),
        "seed_build": seed_build,
        "host_tools": {"sha256": tool_hashes, "cargo": cargo_version, "rustc": rust_version,
                       "rustc_invoked": {"path": str(compiler), "sha256": digest(compiler)},
                       "z3": Z3_VERSION},
        "kernel": kernel_record, "reader": reader_record, "elf": executables,
        "checked_frames": [case["name"] for case in cases], "frame_rust_sha256": frame_results,
        "projector_inputs": projector, "commands": run.commands,
    }, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("checkout", "output", "toolchain-bin", "cargo-home", "linker", "z3"):
        parser.add_argument(f"--{option}", type=Path, required=True)
    for tool in ("linker", "z3"):
        parser.add_argument(f"--{tool}-sha256", required=True)
    seed = parser.add_mutually_exclusive_group()
    seed.add_argument("--cargo-target", type=Path)
    seed.add_argument("--cached-seed", type=Path)
    parser.add_argument("--cached-seed-sha256")
    parser.add_argument("--jobs", type=int, choices=range(1, 9), default=1)
    args = parser.parse_args()
    if bool(args.cached_seed) != bool(args.cached_seed_sha256):
        parser.error("--cached-seed and --cached-seed-sha256 must be supplied together")
    try:
        print(build(args))
    except (BootstrapError, OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
