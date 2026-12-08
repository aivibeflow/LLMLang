"""Run the opt-in ADR-016 compiler bootstrap and conformance checks."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import re
import stat
import subprocess
import sys
import tarfile
from pathlib import Path

from bootstrap import seed_suite


RUST_VERSION = "1.85.1"
RUST_COMMIT = "4eb161250e340c8f48f66e2b929ef4a5bed7c181"
TARGET = "x86_64-unknown-linux-gnu"
Z3_VERSION = "Z3 version 4.13.3 - 64 bit"
FIXTURES = Path(__file__).resolve().with_name("bootstrap") / "cases.json"
KERNEL_FIXTURES = FIXTURES.with_name("kernel-cases.json")
TIMEOUT = 120


class BootstrapError(Exception):
    """An input, build, or conformance check failed."""


def require(condition: bool, message: str) -> None:
    if not condition:
        raise BootstrapError(message)


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def input_files(path: Path) -> dict[str, str]:
    """Describe the regular files in a package directory or input file."""
    files = {}
    entries = sorted(path.rglob("*")) if path.is_dir() else [path]
    for entry in entries:
        mode = entry.lstat().st_mode
        if stat.S_ISDIR(mode):
            continue
        require(stat.S_ISREG(mode), f"nonregular input: {entry}")
        name = entry.relative_to(path).as_posix() if path.is_dir() else entry.name
        files[name] = digest(entry)
    require(bool(files), f"empty input: {path}")
    return files


def executable(path: Path) -> Path:
    path = path.resolve(strict=True)
    require(path.is_file() and os.access(path, os.X_OK), f"not executable: {path}")
    return path


def native_artifact(path: Path) -> dict:
    require(not path.is_symlink(), f"symlink stage artifact: {path}")
    executable(path)
    with path.open("rb") as stream:
        header = stream.read(20)
    require(
        header[:6] == b"\x7fELF\x02\x01"
        and header[16:18] in (b"\x02\x00", b"\x03\x00")
        and header[18:20] == b"\x3e\x00",
        f"expected an x86-64 Linux ELF executable: {path}",
    )
    return {"path": str(path), "sha256": digest(path)}


def read_cases(path: Path, kernel_mode: bool = False) -> list[dict]:
    cases = json.loads(path.read_text(encoding="utf-8"))
    require(isinstance(cases, list), "case manifest must contain a list")
    names, kinds = set(), set()
    for case in cases:
        require(isinstance(case, dict), "each case must be an object")
        name = case.get("name")
        require(isinstance(name, str) and re.fullmatch(r"[a-z0-9-]+", name), "invalid case name")
        require(name not in names, f"duplicate case: {name}")
        names.add(name)
        kind = case.get("kind")
        require(kind in ("run", "reject"), f"{name}: expected kind run or reject")
        kinds.add(kind)
        if kernel_mode:
            expected = {"name", "kind", "stdin"}
            if kind == "run":
                expected.update(("rust", "oracle"))
            require(case.keys() == expected, f"{name}: unexpected or missing kernel case fields")
            for key in expected - {"name", "kind"}:
                relative = case[key]
                require(isinstance(relative, str) and relative, f"{name}: expected a {key} path")
                case[key] = (path.parent / relative).resolve(strict=True)
                require(case[key].is_file(), f"{name}: {key} must be a file")
            continue
        expected = {"name", "input", "kind", "exit"}
        if kind == "run":
            expected.update(("stdout", "stderr"))
            if "oracle" in case:
                expected.add("oracle")
                oracle = case["oracle"]
                require(isinstance(oracle, str) and bool(oracle), f"{name}: expected an oracle path")
                case["oracle"] = (path.parent / oracle).resolve(strict=True)
                require(case["oracle"].is_file(), f"{name}: oracle must be a Rust file")
            require(all(isinstance(case.get(key), str) for key in ("stdout", "stderr")),
                    f"{name}: expected exact stdout and stderr")
        else:
            expected.add("diagnostic")
            require(isinstance(case.get("diagnostic"), str) and case["diagnostic"].strip(),
                    f"{name}: expected a nonempty stderr diagnostic")
        require(case.keys() == expected, f"{name}: unexpected or missing case fields")
        status = case["exit"]
        require(type(status) is int and (0 if kind == "run" else 1) <= status <= 125,
                f"{name}: invalid expected exit status")
        source = case["input"]
        require(isinstance(source, str) and bool(source), f"{name}: expected an input path")
        case["input"] = (path.parent / source).resolve(strict=True)
        require(case["input"].is_dir(), f"{name}: expected an SPG package directory")
    require(kinds == {"run", "reject"}, "suite must contain both run and reject cases")
    return cases


class Run:
    def __init__(self, root: Path, cargo_home: Path):
        # Refuse stale evidence or artifacts and avoid inheriting compiler overrides.
        root.mkdir(mode=0o700)
        self.root = root
        temporary = root / "tmp"
        temporary.mkdir()
        self.environment = {
            "PATH": "/usr/bin:/bin",
            "LANG": "C",
            "LC_ALL": "C",
            "TZ": "UTC",
            "SOURCE_DATE_EPOCH": "0",
            "TMPDIR": str(temporary),
            "CARGO_HOME": str(cargo_home),
        }
        self.commands = []
        self.artifacts = {}

    def command(self, label: str, *args: str | Path, exit_status: int = 0,
                stdin_path: Path | None = None, timeout: int = TIMEOUT) -> subprocess.CompletedProcess:
        argv = [str(arg) for arg in args]
        stdin = None if stdin_path is None else stdin_path.read_bytes()
        input_args = {"stdin": subprocess.DEVNULL} if stdin is None else {"input": stdin}
        try:
            result = subprocess.run(
                argv, cwd=self.root, env=self.environment, **input_args,
                capture_output=True, timeout=timeout,
            )
        except subprocess.TimeoutExpired as exc:
            raise BootstrapError(f"{label}: command timed out after {timeout}s") from exc
        stdout = self.root / f"{label}.stdout"
        stderr = self.root / f"{label}.stderr"
        stdout.write_bytes(result.stdout)
        stderr.write_bytes(result.stderr)
        command = {
            "name": label, "argv": argv, "exit": result.returncode,
            "stdout_sha256": digest(stdout), "stderr_sha256": digest(stderr),
        }
        if stdin is not None:
            command["stdin"] = {"path": str(stdin_path), "sha256": hashlib.sha256(stdin).hexdigest()}
        self.commands.append(command)
        require(result.returncode == exit_status,
                f"{label}: expected exit {exit_status}, got {result.returncode}; see {stderr}")
        return result

    def emit(self, label: str, compiler: Path, source: Path, output: Path,
             exit_status: int = 0) -> subprocess.CompletedProcess:
        require(not os.path.lexists(output), f"{label}: output already exists: {output}")
        result = self.command(label, compiler, source, exit_status=exit_status)
        if exit_status:
            require(not result.stdout and not os.path.lexists(output),
                    f"{label}: rejected input produced Rust")
        else:
            require(result.stdout.strip(), f"{label}: compiler did not emit Rust on stdout")
            require(not result.stderr, f"{label}: compiler wrote to stderr on success")
            with output.open("xb") as stream:
                stream.write(result.stdout)
            self.artifacts[output] = digest(output)
        return result

    def oracle(self, label: str, source: bytes, oracle: Path) -> Path:
        crate = self.root / f"{label}-oracle.rs"
        with crate.open("xb") as stream:
            stream.write(source + b"\n" + oracle.read_bytes())
        self.artifacts[crate] = digest(crate)
        return crate

    def build(self, label: str, rustc: Path, linker: Path, source: Path, output: Path,
              *, freestanding: bool = False) -> dict:
        require(not os.path.lexists(output), f"{label}: output already exists: {output}")
        options = ["--crate-name", "bootstrap_artifact"]
        if freestanding:
            options = [
                "--crate-type", "bin", "--crate-name", "llmlang_native",
                "-C", "target-cpu=x86-64", "-C", "debuginfo=2",
                "-C", "panic=abort", "-C", "relocation-model=static",
                "-C", "link-arg=-nostartfiles", "-C", "link-arg=-static",
            ]
        self.command(
            label, rustc, "--edition=2021", "--target", TARGET, "-C", f"linker={linker}",
            "-C", "overflow-checks=yes", *options, source, "-o", output,
        )
        artifact = native_artifact(output)
        self.artifacts[output] = artifact["sha256"]
        return artifact


def check_cases(run: Run, stage: str, compiler: Path, cases: list[dict],
                rustc: Path, linker: Path) -> dict[str, Path]:
    outputs = {}
    for case in cases:
        label = f"{stage}-{case['name']}"
        rust = run.root / f"{label}.rs"
        if case["kind"] == "reject":
            result = run.emit(label, compiler, case["input"], rust, case["exit"])
            require(case["diagnostic"].encode() in result.stderr, f"{label}: missing expected diagnostic")
        else:
            run.emit(label, compiler, case["input"], rust)
            binary = run.root / label
            crate = rust
            if "oracle" in case:
                crate = run.oracle(label, rust.read_bytes(), case["oracle"])
            run.build(f"{label}-build", rustc, linker, crate, binary)
            result = run.command(f"{label}-run", binary, exit_status=case["exit"])
            require(result.stdout == case["stdout"].encode(), f"{label}: unexpected stdout")
            require(result.stderr == case["stderr"].encode(), f"{label}: unexpected stderr")
            outputs[case["name"]] = rust
    return outputs


def check_equal(left: Path, right: Path) -> str:
    require(left.read_bytes() == right.read_bytes(), f"emitted Rust differs: {left.name} and {right.name}")
    return digest(left)


def rebuild(run: Run, seed: Path, package: Path, cases: list[dict], rustc: Path,
            linker: Path, stages: dict) -> dict:
    seed_record = stages["stage0"]
    stage1_rust = run.root / "stage1.rs"
    stage2_rust = run.root / "stage2.rs"
    reemitted_rust = run.root / "stage2-reemit.rs"
    stage1, stage2 = run.root / "stage1", run.root / "stage2"
    run.emit("stage0-emit-compiler", seed, package, stage1_rust)
    stage1_record = run.build("stage1-build", rustc, linker, stage1_rust, stage1)
    run.emit("stage1-emit-compiler", stage1, package, stage2_rust)
    stage2_record = run.build("stage2-build", rustc, linker, stage2_rust, stage2)
    require(not stage1.samefile(stage2), "stage executables share the same file")
    for artifact in (stage1_record, stage2_record):
        require(artifact["sha256"] != seed_record["sha256"], "stage executable matches the Rust seed")
    run.emit("stage2-emit-compiler", stage2, package, reemitted_rust)

    stage1_outputs = check_cases(run, "stage1", stage1, cases, rustc, linker)
    stage2_outputs = check_cases(run, "stage2", stage2, cases, rustc, linker)
    require(not stage1.samefile(stage2), "stage executables share the same file")
    compiler_rust = check_equal(stage2_rust, reemitted_rust)
    matching_rust = {
        "compiler": compiler_rust,
        "positive_cases": {name: check_equal(left, stage2_outputs[name])
                           for name, left in stage1_outputs.items()},
    }
    stages.update({
        "stage1": stage1_record | {"built_by": "stage0", "rust_sha256": digest(stage1_rust)},
        "stage2": stage2_record | {"built_by": "stage1", "rust_sha256": compiler_rust},
    })
    return matching_rust


def check_kernel_cases(run: Run, kernel: Path, cases: list[dict],
                       rustc: Path, linker: Path) -> dict[str, str]:
    emissions = {}
    for case in cases:
        name = case["name"]
        label = f"kernel-{name}"
        reject = case["kind"] == "reject"
        result = run.command(label, kernel, stdin_path=case["stdin"], exit_status=int(reject))
        require(not result.stderr, f"{label}: unexpected stderr")
        if reject:
            require(not result.stdout, f"{label}: rejected LS1 emitted Rust")
            continue
        expected = case["rust"].read_bytes()
        require(result.stdout and result.stdout == expected,
                f"{label}: emitted Rust differs from {case['rust']}")
        emissions[name] = hashlib.sha256(result.stdout).hexdigest()
        crate = run.oracle(label, result.stdout, case["oracle"])
        binary = run.root / f"{label}-oracle"
        run.build(f"{label}-rustc", rustc, linker, crate, binary)
        observed = run.command(f"{label}-oracle-run", binary)
        require(not observed.stdout and not observed.stderr, f"{label}: unexpected oracle output")
    return emissions


def build_seed_program(run: Run, seed: Path, bundle: Path, rustc: Path, linker: Path,
                       name: str, *, freestanding: bool = False) -> tuple[Path, dict]:
    first = run.root / f"{name}.rs"
    replay = run.root / f"{name}-reemit.rs"
    run.emit(f"stage0-emit-{name}", seed, bundle, first)
    run.emit(f"stage0-reemit-{name}", seed, bundle, replay)
    emission = check_equal(first, replay)
    binary = run.root / name
    artifact = run.build(f"seed-built-{name}-build", rustc, linker, first, binary,
                         freestanding=freestanding)
    require(artifact["sha256"] != digest(seed), f"{name} executable matches the Rust seed")
    return binary, {"artifact": artifact, "built_by": "stage0", "rust_sha256": emission}


def check_kernel(run: Run, seed: Path, bundle: Path, cases: list[dict],
                 rustc: Path, linker: Path) -> dict:
    kernel, record = build_seed_program(run, seed, bundle, rustc, linker, "kernel")
    record["matching_ls1_rust_sha256"] = check_kernel_cases(run, kernel, cases, rustc, linker)
    return record


def check_reader(run: Run, seed: Path, bundle: Path, canonical: Path, truncated: Path,
                 rustc: Path, linker: Path, readelf: Path) -> dict:
    reader, record = build_seed_program(run, seed, bundle, rustc, linker, "reader", freestanding=True)
    elf = run.command("reader-elf", readelf, "--program-headers", "--dynamic", "--wide", reader)
    require(not elf.stderr and b"INTERP" not in elf.stdout and b"(NEEDED)" not in elf.stdout,
            "reader must have no ELF interpreter or shared-library dependencies")
    for case, stdin, status in (("canonical", canonical, 0), ("truncated", truncated, 1)):
        result = run.command(f"reader-{case}", reader, stdin_path=stdin, exit_status=status)
        require(not result.stdout and not result.stderr, f"reader-{case}: unexpected output")
    return record


def bootstrap(args: argparse.Namespace) -> Path:
    require(platform.system() == "Linux" and platform.machine() == "x86_64", f"requires {TARGET}")
    toolchain = args.toolchain_bin.resolve(strict=True)
    rustc, cargo = (executable(toolchain / name) for name in ("rustc", "cargo"))
    linker = executable(args.linker)
    require(digest(linker) == args.linker_sha256, "linker SHA-256 does not match the declared pin")
    z3 = None
    if args.z3 is not None:
        z3 = executable(args.z3)
        require(native_artifact(z3)["sha256"] == args.z3_sha256,
                "Z3 SHA-256 does not match the declared pin")
    cargo_home = args.cargo_home.resolve(strict=True)
    require(cargo_home.is_dir(), f"Cargo home must be a directory: {cargo_home}")
    output = args.output.resolve()
    suite = args.seed_suite is not None
    tool_paths = [rustc, cargo, linker]
    if z3 is not None:
        tool_paths.append(z3)
    if suite:
        git = executable(Path("/usr/bin/git"))
        readelf = executable(Path("/usr/bin/readelf"))
        tool_paths.extend((git, readelf))
    tools = {str(path): digest(path) for path in tool_paths}

    run = None
    if suite:
        repository = args.seed_suite.resolve(strict=True)
        run = Run(output, cargo_home)
        sources, kernel_bundle, reader_bundle, dump, truncated = seed_suite.prepare(run, git, repository)
        args.seed_manifest = sources / seed_suite.SEED_MANIFEST
        args.seed_bin = "llmlang-stage0"
        args.additional_source = [sources / path for path in seed_suite.SEED_SOURCES]
        args.kernel_input = kernel_bundle

    manifest = args.seed_manifest.resolve(strict=True)
    require(manifest.name == "Cargo.toml" and manifest.is_file(), "expected a seed Cargo.toml")
    require((manifest.parent / "Cargo.lock").is_file(), "expected Cargo.lock beside the seed manifest")
    require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_-]*", args.seed_bin), "invalid seed binary name")
    cases_path = args.cases.resolve(strict=True)
    kernel_mode = args.kernel_input is not None
    cases = read_cases(cases_path, kernel_mode)
    additional_sources = [path.resolve(strict=True) for path in args.additional_source]
    inputs = {manifest.parent, cases_path, *additional_sources}
    inputs.update(value for case in cases for value in case.values() if isinstance(value, Path))
    bundle = None
    if kernel_mode:
        bundle = args.kernel_input.resolve(strict=True)
        require(bundle.is_dir() and (bundle / "stage0-bundle.json").is_file(),
                "expected an SPG bundle directory with stage0-bundle.json")
        inputs.add(bundle)
    package = None
    if args.compiler_input is not None:
        package = args.compiler_input.resolve(strict=True)
        require(package.is_dir(), "compiler input must be an SPG package directory")
        inputs.add(package)
    if suite:
        inputs.update((reader_bundle, truncated, *(
            sources / seed_suite.PACKAGES / name for name in seed_suite.SNAPSHOTS
        )))
    require(not any(path == output or path in output.parents for path in inputs),
            "output directory must be outside all inputs")
    fingerprints = {str(path): input_files(path) for path in sorted(inputs)}
    if run is None:
        run = Run(output, cargo_home)
    if suite:
        run.environment.update({
            "CARGO_INCREMENTAL": "0", "CARGO_PROFILE_DEV_DEBUG": "0",
            "RUSTC_WRAPPER": "", "RUSTC_WORKSPACE_WRAPPER": "",
        })
    rust_version = run.command("rustc-version", rustc, "-vV").stdout.decode()
    require(f"release: {RUST_VERSION}" in rust_version.splitlines()
            and f"commit-hash: {RUST_COMMIT}" in rust_version.splitlines()
            and f"host: {TARGET}" in rust_version.splitlines(),
            f"expected rustc {RUST_VERSION} for {TARGET}")
    cargo_version = run.command("cargo-version", cargo, "--version").stdout.decode().strip()
    require(cargo_version.startswith(f"cargo {RUST_VERSION} "), f"expected Cargo {RUST_VERSION}")
    linker_version = run.command("linker-version", linker, "--version").stdout.decode().strip()

    host_tools = {"rustc": rust_version, "cargo": cargo_version,
                  "linker": linker_version, "sha256": tools}
    if z3 is not None:
        version = run.command("z3-version", z3, "--version")
        require(version.stdout == Z3_VERSION.encode() + b"\n" and not version.stderr,
                f"expected {Z3_VERSION}")
        run.environment["Z3"] = str(z3)
        host_tools["z3"] = {"path": str(z3), "version": Z3_VERSION, "sha256": tools[str(z3)]}

    target_dir = run.root / "seed-target"
    run.environment.update({"RUSTC": str(rustc), "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER": str(linker)})
    run.command(
        "stage0-build", cargo, "build", "--offline", "--locked", "--manifest-path", manifest,
        "--target", TARGET, "--target-dir", target_dir, "--bin", args.seed_bin,
    )
    seed = target_dir / TARGET / "debug" / args.seed_bin
    seed_record = native_artifact(seed)

    stages = {"stage0": seed_record}
    results = {"scope": "stage0-conformance", "matching_rust_sha256": None}
    if bundle is None:
        check_cases(run, "stage0", seed, cases, rustc, linker)
        if package is not None:
            results["scope"] = "three-stage-rebuild"
            results["matching_rust_sha256"] = rebuild(run, seed, package, cases, rustc, linker, stages)
    else:
        results["scope"] = "seed-built-kernel-conformance"
        results["kernel"] = check_kernel(run, seed, bundle, cases, rustc, linker)
        if suite:
            results["scope"] = "seed-built-kernel-and-reader-conformance"
            results["source_revisions"] = seed_suite.REVISIONS
            results["reader"] = check_reader(run, seed, reader_bundle, dump, truncated,
                                             rustc, linker, readelf)

    require(fingerprints == {str(path): input_files(path) for path in sorted(inputs)},
            "bootstrap inputs changed during the run")
    require(tools == {str(path): digest(path) for path in tool_paths},
            "host tools changed during the run")
    require(seed_record == native_artifact(seed), "Rust seed changed during the run")
    for path, sha256 in run.artifacts.items():
        require(not path.is_symlink() and path.is_file() and digest(path) == sha256,
                f"artifact changed during the run: {path}")

    evidence = run.root / "evidence.json"
    with evidence.open("x", encoding="utf-8") as stream:
        json.dump({
            "target": TARGET,
            "host_tools": host_tools,
            "environment": run.environment,
            "inputs": fingerprints,
            "stages": stages,
            **results,
            "commands": run.commands,
        }, stream, indent=2, sort_keys=True)
        stream.write("\n")
    return evidence


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--seed-manifest", type=Path, help="Rust seed Cargo.toml")
    parser.add_argument("--additional-source", type=Path, action="append", default=[],
                        help="record a source file or directory outside the seed crate or SPG packages")
    parser.add_argument("--seed-bin", help="Cargo binary target for the seed")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--compiler-input", type=Path, help="LLMLang compiler SPG package")
    mode.add_argument("--kernel-input", type=Path, help="verify the seed-built kernel from this SPG bundle")
    mode.add_argument("--seed-suite", type=Path,
                      help="run the pinned kernel and reader suite using this local Git repository")
    mode.add_argument("--seed-only", action="store_true", help="run and record Stage 0 conformance only")
    parser.add_argument("--cases", type=Path, help="conformance case manifest")
    parser.add_argument("--toolchain-bin", type=Path, required=True, help="installed Rust 1.85.1 toolchain bin")
    parser.add_argument("--cargo-home", type=Path, required=True, help="prepared offline Cargo home")
    parser.add_argument("--linker", type=Path, required=True, help="declared Linux host linker driver")
    parser.add_argument("--linker-sha256", required=True, help="expected SHA-256 of the linker driver")
    parser.add_argument("--z3", type=Path, help="explicit Z3 4.13.3 executable")
    parser.add_argument("--z3-sha256", help="expected SHA-256 of the Z3 executable")
    parser.add_argument("--output", type=Path, required=True, help="fresh artifact directory")
    try:
        args = parser.parse_args()
        if args.seed_suite is not None:
            if args.seed_manifest or args.seed_bin or args.additional_source or args.cases:
                parser.error("--seed-suite selects its own pinned seed sources and cases")
        elif args.seed_manifest is None or args.seed_bin is None:
            parser.error("--seed-manifest and --seed-bin are required outside --seed-suite")
        if args.seed_only and args.cases is None:
            parser.error("--seed-only requires --cases for the supported seed profile")
        if (args.kernel_input is not None or args.seed_suite is not None) and args.z3 is None:
            parser.error("kernel conformance requires --z3 and --z3-sha256")
        if (args.z3 is None) != (args.z3_sha256 is None):
            parser.error("--z3 and --z3-sha256 must be supplied together")
        if args.cases is None:
            args.cases = KERNEL_FIXTURES if args.kernel_input or args.seed_suite else FIXTURES
        evidence = bootstrap(args)
    except (BootstrapError, OSError, ValueError, tarfile.TarError) as exc:
        print(f"bootstrap failed: {exc}", file=sys.stderr)
        return 1
    if args.seed_suite is not None:
        scope = "Seed-built kernel and reader conformance"
    elif args.seed_only:
        scope = "Stage 0 conformance"
    elif args.kernel_input is not None:
        scope = "Seed-built kernel conformance"
    else:
        scope = "Three-stage bootstrap checks"
    print(f"{scope} passed. Evidence: {evidence}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
