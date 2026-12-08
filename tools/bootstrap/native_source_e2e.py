"""Check native interface admission and canonical-source transport to the Rust emitter."""

import argparse
import json
from pathlib import Path
import shutil
import sys

from bootstrap_conformance import (
    BootstrapError, Run, check_equal, digest, input_files, native_artifact, require,
)

FIXTURE = Path(__file__).resolve().with_name("native-call")
INTERFACE = "scalar_call_fixture.compute"
MISSING = "scalar_call_fixture.absent"


def validate_tables(run: Run, reader: Path, package: Path) -> None:
    for table in ("functions", "function_signatures"):
        result = run.command(f"reader-{table}", reader, table, package / f"{table}.index.json",
                             stdin_path=package / f"{table}.dump")
        require(not result.stdout and not result.stderr, f"unexpected reader output for {table}")


def native_pipeline(run: Run, selector: Path, projector: Path, kernel: Path,
                    package: Path, interface: str, label: str) -> tuple[Path, Path, Path]:
    select = f"{label}-select"
    selected = run.command(select, selector, package, interface)
    require(selected.stdout and not selected.stderr, f"{select}: expected admitted canonical source")
    source = run.root / f"{select}.stdout"

    project = f"{label}-project"
    projected = run.command(project, projector, "project-call", stdin_path=source)
    require(projected.stdout.startswith(b"LSC") and not projected.stderr,
            f"{project}: expected a native LSC projection")
    representation = run.root / f"{project}.stdout"

    emit = f"{label}-emit"
    emitted = run.command(emit, kernel, stdin_path=representation)
    require(emitted.stdout.strip() and not emitted.stderr, f"{emit}: expected emitted Rust")
    return source, representation, run.root / f"{emit}.stdout"


def reject_bundles(run: Run, selector: Path, package: Path, interface: str) -> Path:
    absent = run.command("reject-missing-interface", selector, package, MISSING, exit_status=1)
    require(not absent.stdout, "selector emitted source for a missing interface")

    malformed = run.root / "unsupported-package"
    shutil.copytree(package, malformed)
    manifest = malformed / "manifest.json"
    data = json.loads(manifest.read_text(encoding="utf-8"))
    data["profile"] = "llmlang.spg.tables.unsupported-bootstrap-control"
    manifest.write_text(json.dumps(data, separators=(",", ":")) + "\n", encoding="utf-8")
    rejected = run.command("reject-unsupported-package", selector, malformed, interface, exit_status=1)
    require(not rejected.stdout, "selector emitted source for an unsupported package")
    return malformed


def check(args: argparse.Namespace) -> Path:
    require(args.interface == INTERFACE, f"fixture requires explicitly selecting {INTERFACE}")
    if not args.components_only:
        require(args.selector is not None and args.projector is not None,
                "MissingNativeCapability: supply --selector and --projector; no native source result was recorded")

    stages = {"reader": args.reader, "kernel": args.kernel}
    if not args.components_only:
        stages.update({"selector": args.selector, "projector": args.projector})
    stages = {name: path.resolve(strict=True) for name, path in stages.items()}
    artifacts = {name: native_artifact(path) for name, path in stages.items()}
    rustc, linker = (path.resolve(strict=True) for path in (args.rustc, args.linker))
    output = args.output.resolve()
    require(FIXTURE != output and FIXTURE not in output.parents, "output must be outside the fixture")
    package = FIXTURE / "scalar_call_fixture"
    fixture_hashes = input_files(FIXTURE)
    run = Run(output, output / "unused-cargo-home")
    validate_tables(run, stages["reader"], package)

    inputs = {str(FIXTURE): fixture_hashes}
    if args.components_only:
        control = run.command("kernel-control", stages["kernel"],
                              stdin_path=FIXTURE / "kernel-control.lsc")
        require(not control.stderr, "unexpected kernel-control stderr")
        rust = output / "kernel-control.stdout"
        scope = "native-source-components-only"
        hashes = {}
    else:
        first = native_pipeline(run, stages["selector"], stages["projector"], stages["kernel"],
                                package, args.interface, "first")
        again = native_pipeline(run, stages["selector"], stages["projector"], stages["kernel"],
                                package, args.interface, "repeat")
        hashes = {name: check_equal(left, right) for name, left, right in
                  zip(("selected_source", "native_lsc", "emitted_rust"), first, again)}
        rust = first[-1]
        rejected = reject_bundles(run, stages["selector"], package, args.interface)
        inputs[str(rejected)] = input_files(rejected)
        scope = "native-source-interface-conformance"

    rust_hash = check_equal(rust, FIXTURE / "expected.rs")
    crate = run.oracle("native-call", rust.read_bytes(), FIXTURE / "oracle.rs")
    binary = output / "native-call-oracle"
    run.build("oracle-build", rustc, linker, crate, binary)
    result = run.command("oracle-run", binary)
    require(not result.stdout and not result.stderr, "unexpected runtime oracle output")
    require(fixture_hashes == input_files(FIXTURE), "canonical fixture changed during the run")
    require(artifacts == {name: native_artifact(path) for name, path in stages.items()},
            "native executable changed during the run")

    evidence = output / "evidence.json"
    with evidence.open("x", encoding="utf-8") as stream:
        json.dump({
            "scope": scope,
            "interface": args.interface,
            "inputs": inputs,
            "artifacts": artifacts,
            "host_tools": {str(path): digest(path) for path in (rustc, linker)},
            "matching_rust_sha256": rust_hash,
            "repeat_stream_sha256": hashes,
            "commands": run.commands,
        }, stream, indent=2, sort_keys=True)
        stream.write("\n")
    return evidence


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("reader", "kernel", "rustc", "linker", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--interface", required=True, help="fully qualified fixture interface")
    parser.add_argument("--selector", type=Path, help="native package admission and interface selector")
    parser.add_argument("--projector", type=Path, help="native project-call executable")
    parser.add_argument("--components-only", action="store_true",
                        help="check the reader and LSC kernel control without native projection")
    args = parser.parse_args()
    try:
        evidence = check(args)
    except (BootstrapError, OSError, ValueError) as exc:
        print(exc, file=sys.stderr)
        return 1
    scope = "Native components" if args.components_only else "Native source interface"
    print(f"{scope} passed. Evidence: {evidence}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
