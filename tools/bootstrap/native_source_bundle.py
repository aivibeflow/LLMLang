"""Build the maintained authenticated reader and its exact compiler source bundle."""

import argparse
import json
from pathlib import Path
import re
import shutil
import sys
import tarfile

from bootstrap import seed_suite
from bootstrap.native_package_to_rust import PIN
from bootstrap.native_provider_proof import SEED, archive, build_program, reuse_seed
from bootstrap.native_saved_projector_producer import RECURSIVE_REVISION
from bootstrap_conformance import (
    BootstrapError, Run, RUST_COMMIT, RUST_VERSION, TARGET, Z3_VERSION,
    digest, executable, input_files, native_artifact, require,
)


READER_REVISION = "ab3a56d392fc9d2b9dda45acbfe714f942fd8108"
READER_SNAPSHOT = "8302356f9ad2aaef195dafa539f385660c2d93cf6d46d38aeedddb0287dd34c3"
RECURSIVE_SNAPSHOT = "236fc800edd245573d225d52317551ba2ec0947c13285b4c7a7a29f422f21d7a"
READER = "bootstrap_spg_framing"
KERNEL = "bootstrap_scalar"


def reuse_reader(path, reader_bundle, tools, seed, output):
    original_hash = digest(path)
    reader, _, original = verify_bundle(path)
    require(original["host_tools"] == tools and original["seed"]["sha256"] == seed["sha256"],
            "saved reader uses different host tools or Stage 0")
    old_bundle = path.parent / "reader-bundle"
    require(original["source_inputs"][str(old_bundle)] == input_files(reader_bundle),
            "saved reader uses different source bundle bytes")
    expected = {"stage0-emit-reader", "stage0-reemit-reader", "link-reader"}
    require(expected <= {step["name"] for step in original["commands"] if step["exit"] == 0},
            "saved reader receipt lacks both Stage 0 emissions and the host link")
    for name in ("reader", "reader.rs", "reader-repeat.rs"):
        shutil.copy2(path.parent / name, output / name)
    copied = output / reader.name
    artifact = native_artifact(copied)
    artifact["emitted_rust_sha256"] = original["reader"]["emitted_rust_sha256"]
    require(artifact["sha256"] == original["reader"]["sha256"]
            and digest(output / "reader.rs") == digest(output / "reader-repeat.rs") == artifact["emitted_rust_sha256"],
            "copied reader or emitted Rust differs")
    require(digest(path) == original_hash, "saved reader receipt changed")
    return copied, artifact, {"path": str(path), "sha256": original_hash}


def prepare(args):
    require(re.fullmatch(r"[0-9a-f]{40}", args.kernel_revision), "expected a full kernel commit SHA")
    require(PIN.fullmatch(args.kernel_snapshot), "expected a lowercase kernel snapshot pin")
    checkout = args.checkout.resolve(strict=True)
    run = Run(args.output.resolve(), args.cargo_home.resolve(strict=True))
    git = executable(Path("/usr/bin/git"))
    toolchain = args.toolchain_bin.resolve(strict=True)
    rustc, cargo, linker, z3 = (executable(path) for path in
                               (toolchain / "rustc", toolchain / "cargo", args.linker, args.z3))
    tools = {str(path): digest(path) for path in (git, rustc, cargo, linker, z3)}
    require(tools[str(linker)] == args.linker_sha256, "linker SHA-256 does not match the declared pin")
    require(tools[str(z3)] == args.z3_sha256, "Z3 SHA-256 does not match the declared pin")
    rust_version = run.command("rustc-version", rustc, "-vV").stdout.decode().splitlines()
    require({f"release: {RUST_VERSION}", f"commit-hash: {RUST_COMMIT}", f"host: {TARGET}"} <= set(rust_version),
            f"expected pinned Rust {RUST_VERSION} for {TARGET}")
    require(run.command("cargo-version", cargo, "--version").stdout.startswith(f"cargo {RUST_VERSION} ".encode()),
            f"expected Cargo {RUST_VERSION}")
    require(run.command("z3-version", z3, "--version").stdout == Z3_VERSION.encode() + b"\n",
            f"expected {Z3_VERSION}")
    run.environment["Z3"] = str(z3)
    kernel_tree = run.command("kernel-tree", git, "-C", checkout, "rev-parse",
                              f"{args.kernel_revision}^{{tree}}").stdout.decode().strip()
    reader_tree = run.command("reader-tree", git, "-C", checkout, "rev-parse",
                              f"{READER_REVISION}^{{tree}}").stdout.decode().strip()

    seed_sources, reader_sources, kernel_sources = (run.root / f"{name}-sources" for name in
                                                     ("seed", "reader", "kernel"))
    for path in (seed_sources, reader_sources, kernel_sources):
        path.mkdir()
    archive(run, git, checkout, "seed", SEED, seed_sources, (
        seed_suite.SEED_MANIFEST.parent, *seed_suite.SEED_SOURCES,
        *(seed_suite.PACKAGES / name for name in (*seed_suite.DEPENDENCIES, KERNEL)),
    ))
    archive(run, git, checkout, "reader", READER_REVISION, reader_sources, (seed_suite.PACKAGES / READER,))
    archive(run, git, checkout, "kernel", args.kernel_revision, kernel_sources, (seed_suite.PACKAGES / KERNEL,))
    seed = run.root / "llmlang-stage0"
    seed_record = reuse_seed(args.seed_receipt.resolve(strict=True), seed_sources, tools, seed)
    seed_elf = native_artifact(seed)

    pins = seed_suite.SNAPSHOTS | {READER: READER_SNAPSHOT, KERNEL: args.kernel_snapshot}
    reader_bundle, kernel_bundle = (run.root / f"{name}-bundle" for name in ("reader", "kernel"))
    seed_suite.write_bundle(reader_bundle, seed_sources, READER, seed_suite.HOSTED,
                            snapshots=pins, entry_sources=reader_sources)
    seed_suite.write_bundle(kernel_bundle, seed_sources, KERNEL, seed_suite.HOSTED,
                            snapshots=pins, entry_sources=kernel_sources)
    inputs = {str(p): input_files(p) for p in (seed_sources, reader_sources, kernel_sources,
                                              reader_bundle, kernel_bundle)}
    reader_build_receipt = None
    if args.reader_build_receipt:
        reader, artifact, reader_build_receipt = reuse_reader(
            args.reader_build_receipt.resolve(strict=True), reader_bundle, tools, seed_elf, run.root,
        )
    else:
        reader, artifact = build_program(run, seed, reader_bundle, "reader", rustc, linker)
    require(artifact["sha256"] == digest(reader) and seed_elf == native_artifact(seed), "built artifact changed")
    require(all(files == input_files(Path(path)) for path, files in inputs.items()), "archived inputs changed")
    require(tools == {str(path): digest(path) for path in (git, rustc, cargo, linker, z3)}, "host tools changed")
    evidence = {
        "scope": "authenticated-source-bundle-preparation",
        "seed_revision": SEED, "seed_receipt": seed_record, "seed": seed_elf,
        "reader_revision": READER_REVISION, "reader_snapshot": READER_SNAPSHOT, "reader_tree": reader_tree,
        "kernel_revision": args.kernel_revision, "kernel_snapshot": args.kernel_snapshot, "kernel_tree": kernel_tree,
        "dependencies": {dep: pins[dep] for dep in seed_suite.DEPENDENCIES},
        "reader": artifact, "reader_build_receipt": reader_build_receipt,
        "source_inputs": inputs, "host_tools": tools, "commands": run.commands,
    }
    result = run.root / "bundle.json"
    result.write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return result


def verify_bundle(path):
    receipt = json.loads(path.read_bytes())
    require(receipt["scope"] == "authenticated-source-bundle-preparation"
            and receipt["seed_revision"] == SEED and receipt["reader_revision"] == READER_REVISION
            and receipt["reader_snapshot"] == READER_SNAPSHOT, "unexpected bundle reader provenance")
    deps = {dep: seed_suite.SNAPSHOTS[dep] for dep in seed_suite.DEPENDENCIES}
    require(receipt["dependencies"] == deps, "unexpected bundle dependencies")
    reader, bundle = path.parent / "reader", path.parent / "kernel-bundle"
    reader_bundle = path.parent / "reader-bundle"
    for root, name, snapshot in ((bundle, KERNEL, receipt["kernel_snapshot"]),
                                  (reader_bundle, READER, READER_SNAPSHOT)):
        require(receipt["source_inputs"][str(root)] == input_files(root), "sealed bundle inputs changed")
        index = json.loads((root / "stage0-bundle.json").read_bytes())
        require(index["profile"] == seed_suite.HOSTED
                and index["package"] == {"path": name, "snapshot_id": snapshot}
                and index["dependencies"] == [{"path": dep, "snapshot_id": pin} for dep, pin in deps.items()],
                "sealed bundle catalog differs")
    require(all(receipt["reader"][key] == value for key, value in native_artifact(reader).items()),
            "generated bundle reader executable changed")
    emitted = receipt["reader"]["emitted_rust_sha256"]
    require(emitted == digest(path.parent / "reader.rs") == digest(path.parent / "reader-repeat.rs"),
            "bundle reader Rust output changed")
    return reader, bundle, receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "seed-receipt", "toolchain-bin", "cargo-home", "linker", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("linker-sha256", "z3-sha256"):
        parser.add_argument(f"--{name}", required=True)
    parser.add_argument("--reader-build-receipt", type=Path,
                        help="reuse a generated reader after checking identical seed, tools, and source bundle")
    parser.add_argument("--kernel-revision", default=RECURSIVE_REVISION)
    parser.add_argument("--kernel-snapshot", default=RECURSIVE_SNAPSHOT)
    try:
        result = prepare(parser.parse_args())
    except (BootstrapError, OSError, KeyError, ValueError, tarfile.TarError) as exc:
        print(exc, file=sys.stderr)
        return 1
    print(result)
    return 0


if __name__ == "__main__":
    sys.exit(main())
