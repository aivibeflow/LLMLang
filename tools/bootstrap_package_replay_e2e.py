"""Qualify the pinned package replay using generated LLMLang executables."""

import argparse
import json
from pathlib import Path
import shutil
import sys

from bootstrap import package_replay as replay
from bootstrap_conformance import Run, check_equal, digest, input_files, native_artifact, require


def check(args: argparse.Namespace) -> Path:
    reader, kernel, rustc, linker = (
        path.resolve(strict=True) for path in (args.reader, args.kernel, args.rustc, args.linker)
    )
    artifacts = {"reader": native_artifact(reader), "kernel": native_artifact(kernel)}
    require(artifacts["reader"]["sha256"] != artifacts["kernel"]["sha256"],
            "expected distinct reader and kernel executables")
    root = args.output.resolve()
    run = Run(root, root / "unused-cargo-home")
    fixture = replay.FIXTURE
    package = fixture / "scalar_bridge_fixture"
    inputs = input_files(fixture)
    program = fixture / "compute.ls1"

    for table in replay.TABLES:
        result = run.command(f"typed-reader-{table}", reader, table, package / f"{table}.index.json",
                             stdin_path=package / f"{table}.dump")
        require(not result.stdout and not result.stderr, f"unexpected typed {table} output")
    malformed = root / "truncated-functions.dump"
    malformed.write_bytes((package / "functions.dump").read_bytes()[:-1])
    index = package / "functions.index.json"
    result = run.command("typed-reader-truncated", reader, "functions", index,
                         stdin_path=malformed, exit_status=1)
    require(not result.stdout and not result.stderr, "unexpected typed rejection output")

    offsets = json.loads(index.read_text(encoding="utf-8"))
    incorrect = root / "incorrect-functions.index.json"
    incorrect.write_text(json.dumps({key: offset + 1 for key, offset in offsets.items()},
                                    separators=(",", ":")) + "\n", encoding="utf-8")
    result = run.command("typed-reader-wrong-offset", reader, "functions", incorrect,
                         stdin_path=package / "functions.dump", exit_status=1)
    require(not result.stdout and not result.stderr, "unexpected index rejection output")

    oracle = run.command("direct-kernel", kernel, stdin_path=program)
    require(not oracle.stderr and oracle.stdout == (fixture / "expected.rs").read_bytes(),
            "direct kernel Rust differs from the fixture")
    argv = [sys.executable, "-B", Path(replay.__file__), "--reader", reader, "--kernel", kernel]
    first = run.command("package-replay", *argv, package)
    second = run.command("package-replay-repeat", *argv, package)
    require(not first.stderr and not second.stderr and first.stdout == second.stdout == oracle.stdout,
            "package replay Rust differs from the direct kernel")
    changed = root / "changed-package"
    shutil.copytree(package, changed)
    metadata = changed / "package.json"
    metadata.write_bytes(metadata.read_bytes() + b"\n")
    rejected = run.command("package-replay-reject", *argv, changed, exit_status=1)
    require(not rejected.stdout and rejected.stderr == replay.PACKAGE_MISMATCH.encode() + b"\n",
            "unexpected rejection for changed package")

    source = run.oracle("replay", first.stdout, fixture / "oracle.rs")
    binary = root / "replay-oracle"
    run.build("replay-oracle-build", rustc, linker, source, binary)
    result = run.command("replay-oracle-run", binary)
    require(not result.stdout and not result.stderr, "unexpected runtime oracle output")
    require(inputs == input_files(fixture), "replay fixture changed during the run")
    require(artifacts == {"reader": native_artifact(reader), "kernel": native_artifact(kernel)},
            "reader or kernel artifact changed during the run")

    evidence = root / "evidence.json"
    with evidence.open("x", encoding="utf-8") as stream:
        json.dump({
            "scope": "pinned-package-replay",
            "interface": json.loads((fixture / "pins.json").read_text(encoding="utf-8"))["interface"],
            "artifacts": artifacts,
            "inputs": {str(fixture): inputs},
            "host_tools": {str(path): digest(path) for path in (rustc, linker)},
            "matching_rust_sha256": check_equal(root / "package-replay.stdout",
                                                root / "direct-kernel.stdout"),
            "commands": run.commands,
        }, stream, indent=2, sort_keys=True)
        stream.write("\n")
    return evidence


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("reader", "kernel", "rustc", "linker", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    evidence = check(parser.parse_args())
    print(f"Pinned package replay passed. Evidence: {evidence}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
