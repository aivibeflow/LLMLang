"""Verify a saved projected launcher at the native provider's emission boundary."""

import argparse
import json
from pathlib import Path
import sys

from bootstrap.native_launch_producer import (
    KERNEL_SNAPSHOT, LAUNCH_REVISION, PACKAGE_PINS, READER_REVISION, READER_SNAPSHOT, STDIO_SNAPSHOT,
)
from bootstrap.native_package_to_rust import PIN, sha256
from bootstrap.native_provider_proof import RECORD_FIXTURE, check_driver
from bootstrap.native_validator import FIXTURE as FRAME_FIXTURE
from bootstrap_conformance import (
    BootstrapError, Run, RUST_COMMIT, RUST_VERSION, TARGET, digest, executable, input_files, native_artifact, require,
)


def verify_producer(path):
    source = json.loads(path.read_bytes())
    require(source["scope"] == "native-projected-launch-production",
            "expected a projected launcher production receipt")
    require(source["launch_revision"] == LAUNCH_REVISION and source["reader_revision"] == READER_REVISION,
            "producer sources differ from the requested launch or reader revision")
    require(source["package_snapshots"] == PACKAGE_PINS, "producer dependency snapshots differ")
    require({Path(p).name for p in source["package_files"]} == set(PACKAGE_PINS),
            "producer dependency files are incomplete")
    require(all(files == input_files(Path(p)) for p, files in source["package_files"].items()),
            "producer package files changed")
    require(all(sha == digest(Path(p)) for p, sha in source["host_tools"].items()), "producer tool changed")
    launch = path.parent / "projected-launch"
    kernel = path.parent / "projection-kernel"
    for key, artifact in (("launch", launch), ("projection_kernel", kernel)):
        require(source[key] == native_artifact(artifact), f"saved {key} differs from producer")
    link = source["links"][-1]
    require(Path(link["artifact"]["path"]).name == "compiler-O3"
            and "-C" in link["argv"] and "opt-level=3" in link["argv"]
            and f"llmlang_native={link['linked_archive']}" in link["argv"],
            "producer receipt does not show the tested optimized link")
    require(link["artifact"]["sha256"] == source["launch"]["sha256"]
            and digest(path.parent / "stdio.rlib") == link["linked_archive_sha256"]
            and digest(path.parent / "projected.rs") == link["rust_sha256"], "producer link inputs or output differ")
    require(any(build["sha256"] == link["linked_archive_sha256"]
                and build["path"] == link["linked_archive"] and build["request"]["snapshot_id"] == STDIO_SNAPSHOT
                and build["request"].get("optimize") for build in source["native_builds"]),
            "producer did not record the pinned native stdio archive")
    require(any(build["sha256"] == source["projection_kernel"]["sha256"]
                and build["request"]["snapshot_id"] == KERNEL_SNAPSHOT
                and not build["request"].get("optimize") for build in source["native_builds"]),
            "producer did not record the native source projector")
    return launch, kernel, source


def verify_reader(path):
    receipt = json.loads(path.read_bytes())
    require(receipt["scope"] == "native-validator-emitter-provider-proof"
            and receipt["reader_revision"] == READER_REVISION, "expected a pinned generated reader proof")
    # The reader is the entry package of the archived Stage 0 bundle.
    bundle = path.parent / "reader-bundle"
    source = bundle / "bootstrap_spg_framing"
    spec = json.loads((bundle / "stage0-bundle.json").read_bytes())
    require(spec["package"] == {"path": source.name, "snapshot_id": READER_SNAPSHOT},
            "generated reader bundle selects a different snapshot")
    require(receipt["source_inputs"][str(bundle)] == input_files(bundle), "generated reader bundle changed")
    reader = path.parent / "reader"
    observed = native_artifact(reader)
    require(all(receipt["artifacts"]["reader"][k] == v for k, v in observed.items()),
            "generated reader executable changed")
    return reader


def check_boundary(run, reader, kernel, launcher):
    pins = json.loads((RECORD_FIXTURE / "pins.json").read_bytes())
    package = RECORD_FIXTURE / "package"
    identity = [pins[key] for key in ("implementation_pin", "contract_pin", "signature_pin")]
    fields = run.command("own-source-fields", reader, "selected-fields", package, pins["interface"],
                         pins["snapshot_id"], *identity)
    require(not fields.stderr and sha256(fields.stdout) == pins["fields_sha256"], "own source fields differ")
    selected = run.root / "own-source-fields.stdout"
    projected = run.command("native-project-own-source", kernel, "project-guard", *identity, stdin_path=selected)
    require(not projected.stderr and sha256(projected.stdout) == pins["lsx_sha256"], "own-source LSX differs")
    projected_path = run.root / "native-project-own-source.stdout"
    direct = run.command("saved-emit-projected-source", launcher, stdin_path=projected_path)
    require(not direct.stderr and sha256(direct.stdout) == pins["rust_sha256"], "saved launcher emitted wrong Rust")
    for name, opts in (("saved-project-own-source", ("project-guard", *identity)),
                       ("saved-read-own-source-as-frame", ())):
        refused = run.command(name, launcher, *opts, stdin_path=selected, exit_status=1)
        require(not refused.stdout and not refused.stderr, f"{name}: refused source request emitted output")
    for label in ("scalar", "guard", "truncated"):
        frame = run.root / f"{label}.frame"
        frame.write_bytes(bytes.fromhex((FRAME_FIXTURE / f"{label}.hex").read_text()))
        status = int(label == "truncated")
        emitted = run.command(f"saved-frame-{label}", launcher, stdin_path=frame, exit_status=status)
        require(not emitted.stderr and bool(emitted.stdout) != bool(status), f"{label}: unexpected saved frame result")


def prove(args):
    producer_path = args.launch_receipt.resolve(strict=True)
    reader_path = args.reader_receipt.resolve(strict=True)
    producer_hash, reader_hash = digest(producer_path), digest(reader_path)
    launch, kernel, production = verify_producer(producer_path)
    reader = verify_reader(reader_path)
    artifact_paths = {"reader": reader, "projection_kernel": kernel, "saved_launcher": launch}
    artifacts = {name: native_artifact(path) for name, path in artifact_paths.items()}
    require(len({record["sha256"] for record in artifacts.values()}) == len(artifacts),
            "saved launcher, provider, and source projector must be distinct")
    rustc, linker = executable(args.rustc), executable(args.linker)
    tools = {str(path): digest(path) for path in (rustc, linker)}
    require(PIN.fullmatch(args.linker_sha256) and tools[str(linker)] == args.linker_sha256,
            "linker SHA-256 does not match the declared pin")
    require(production["host_tools"].get(str(rustc)) == tools[str(rustc)], "proof uses a different rustc")
    run = Run(args.output.resolve(), args.cargo_home.resolve(strict=True))
    checkout = Path(__file__).resolve().parents[2]
    git = executable(Path("/usr/bin/git"))
    require(not run.command("checkout-status", git, "-C", checkout, "status", "--porcelain").stdout,
            "harness checkout must be clean")
    head = run.command("checkout-head", git, "-C", checkout, "rev-parse", "HEAD").stdout.decode().strip()
    tree = run.command("checkout-tree", git, "-C", checkout, "rev-parse", "HEAD^{tree}").stdout.decode().strip()
    version = run.command("rustc-version", rustc, "-vV").stdout.decode().splitlines()
    require({f"release: {RUST_VERSION}", f"commit-hash: {RUST_COMMIT}", f"host: {TARGET}"} <= set(version),
            f"expected pinned Rust {RUST_VERSION} for {TARGET}")

    fixture_inputs = {str(path): input_files(path) for path in (RECORD_FIXTURE, FRAME_FIXTURE)}
    check_driver(run, reader, kernel, rustc, linker, False, RECORD_FIXTURE, launch)
    check_boundary(run, reader, kernel, launch)
    require(tools == {str(path): digest(path) for path in (rustc, linker)}, "proof host tool changed")
    require(artifacts == {name: native_artifact(path) for name, path in artifact_paths.items()},
            "proof executable changed")
    require(producer_hash == digest(producer_path) and reader_hash == digest(reader_path), "input receipt changed")
    require(all(files == input_files(Path(path)) for path, files in fixture_inputs.items()), "proof fixture changed")
    evidence = run.root / "evidence.json"
    evidence.write_text(json.dumps({
        "scope": "native-own-record-saved-launch-proof",
        "launch_revision": LAUNCH_REVISION,
        "checkout_head": head, "checkout_tree": tree,
        "producer_receipt": {"path": str(producer_path), "sha256": producer_hash},
        "generated_reader_receipt": {"path": str(reader_path), "sha256": reader_hash},
        "artifacts": artifacts, "host_tools": tools, "fixture_inputs": fixture_inputs,
        "package_snapshots": production["package_snapshots"],
        "stdio_archive_sha256": production["links"][-1]["linked_archive_sha256"],
        "native_builds": production["native_builds"],
        "native_projector_commands": ["project-guard"],
        "commands": run.commands,
    }, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("launch-receipt", "reader-receipt", "rustc", "linker", "cargo-home", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--linker-sha256", required=True)
    try:
        evidence = prove(parser.parse_args())
    except (BootstrapError, KeyError, IndexError, OSError, ValueError) as exc:
        print(exc, file=sys.stderr)
        return 1
    print(f"native-own-record-saved-launch-proof. Evidence: {evidence}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
