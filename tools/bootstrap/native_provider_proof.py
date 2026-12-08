"""Build the pinned native provider path and check a selected compiler function."""

import argparse
import io
import json
from pathlib import Path
import re
import shutil
import sys
import tarfile

from bootstrap import native_validator, seed_suite
from bootstrap.native_package_to_rust import PIN, sha256
from bootstrap_conformance import (
    BootstrapError, Run, RUST_COMMIT, RUST_VERSION, TARGET, Z3_VERSION, check_equal,
    digest, executable, input_files, native_artifact, require,
)

SEED = "24ae2b77297e7eb0850f3a073db3b93af08218c4"
KERNEL_SNAPSHOT = "35207dc22dadfe56ed3e42f3ed7f700aa4b56acdbb957261a4814071a887378f"
RECORD_KERNEL = "48c793df5118ff3bed47aa225bf1f6e8e8f18db7"
RECORD_KERNEL_SNAPSHOT = "9d791282ea7ed870f1ca49fc8221ea0122ce832d09c1159bbbc4b7afca2708cd"
FIXTURE = Path(__file__).resolve().with_name("provider-guard")
RECORD_FIXTURE = FIXTURE.with_name("provider-record")
TOOLS = FIXTURE.parents[1]


def archive(run, git, checkout, label, revision, destination, paths):
    result = run.command(f"archive-{label}", git, "-C", checkout, "archive", "--format=tar",
                         revision, *paths)
    with tarfile.open(fileobj=io.BytesIO(result.stdout), mode="r:") as stream:
        stream.extractall(destination, filter="data")


def build_program(run, seed, bundle, name, rustc, linker):
    source = run.root / f"{name}.rs"
    repeat = run.root / f"{name}-repeat.rs"
    run.emit(f"stage0-emit-{name}", seed, bundle, source)
    run.emit(f"stage0-reemit-{name}", seed, bundle, repeat)
    binary = run.root / name
    source_hash = check_equal(source, repeat)
    return binary, run.build(f"link-{name}", rustc, linker, source, binary) | {
        "emitted_rust_sha256": source_hash,
    }


def verify_receipt(receipt, pins, package, reader, kernel, rust, launcher=None):
    scope = "native-guard-saved-launch-package-to-rust" if launcher else "native-guard-package-to-rust"
    require(receipt["scope"] == scope, "unexpected driver scope")
    require(receipt["package"] == str(package), "driver used different package")
    for key in ("interface", "snapshot_id", "implementation_pin", "contract_pin", "signature_pin"):
        require(receipt[key] == pins[key], f"driver {key} differs from fixture")
    require(receipt["package_files"] == input_files(package), "driver package bytes differ")
    artifacts = {"reader": native_artifact(reader), "kernel": native_artifact(kernel)}
    if launcher is not None:
        artifacts["launcher"] = native_artifact(launcher)
    require(receipt["artifacts"] == artifacts, "driver executable identities differ")
    commands = receipt["commands"]
    names = ["package", "snapshot", "resolve", "selected-fields", "project-guard", "emit-rust"]
    require([command["name"] for command in commands] == names, "driver stages differ")
    private = commands[0]["argv"][2]
    impl, contract, signature = (pins[key] for key in ("implementation_pin", "contract_pin", "signature_pin"))
    arguments = [
        [str(reader), "package", private],
        [str(reader), "snapshot", private, pins["snapshot_id"]],
        [str(reader), "resolve", private, pins["interface"]],
        [str(reader), "selected-fields", private, pins["interface"], pins["snapshot_id"],
         impl, contract, signature],
        [str(kernel), "project-guard", impl, contract, signature],
        [str(launcher or kernel)],
    ]
    require([command["argv"] for command in commands] == arguments, "driver invoked different arguments")
    empty = sha256(b"")
    require(all(command["exit"] == 0 and command["stderr_sha256"] == empty for command in commands),
            "driver recorded a failed stage")
    require(commands[2]["stdout_sha256"] == sha256(f"{impl}\n{contract}\n".encode("ascii")),
            "resolved pins differ")
    require(commands[3]["stdout_sha256"] == pins["fields_sha256"] == commands[4]["stdin_sha256"],
            "exported fields differ from the projector input or fixture")
    lsx_hash = commands[4]["stdout_sha256"]
    require(lsx_hash == commands[5]["stdin_sha256"], "kernel LSX input differs")
    if "lsx_sha256" in pins:
        require(lsx_hash == pins["lsx_sha256"], "kernel LSX bytes differ from fixture")
    require(commands[5]["stdout_sha256"] == sha256(rust) == pins["rust_sha256"],
            "kernel Rust output differs")


def reuse_seed(receipt_path, sources, tools, output):
    receipt = json.loads(receipt_path.read_bytes())
    require(receipt["scope"] in ("verified-missing-provider-export", "native-guard-provider-proof",
                                 "native-record-offset-provider-proof", "native-validator-provider-proof",
                                 "native-validator-emitter-provider-proof")
            and receipt["seed_revision"] == SEED, "seed receipt uses a different proof scope or revision")
    require(receipt["host_tools"] == tools, "seed receipt uses different host tools")
    old_sources = receipt["source_inputs"][str(receipt_path.parent / "sources")]
    reader_prefix = str(seed_suite.PACKAGES / "bootstrap_spg_framing") + "/"
    current = input_files(sources)
    require({p: h for p, h in old_sources.items() if not p.startswith(reader_prefix)}
            == {p: h for p, h in current.items() if not p.startswith(reader_prefix)},
            "seed receipt source bytes differ")
    require(any(command["name"] == "build-seed" and command["exit"] == 0
                and "--offline" in command["argv"] and "--locked" in command["argv"]
                and command["argv"][-2:] == ["--bin", "llmlang-stage0"]
                for command in receipt["commands"]), "seed receipt lacks an offline seed build")
    original = receipt["artifacts"]["stage0"]
    require(original == native_artifact(Path(original["path"])), "receipt seed executable differs")
    shutil.copy2(original["path"], output)
    require(native_artifact(output)["sha256"] == original["sha256"], "copied seed executable differs")
    return {"path": str(receipt_path), "sha256": digest(receipt_path)}


def check_driver(run, reader, kernel, rustc, linker, expect_missing, fixture=FIXTURE, launcher=None):
    pins = json.loads((fixture / "pins.json").read_bytes())
    package = fixture / "package"
    name = "record-offset" if fixture == RECORD_FIXTURE else "guard"
    argv = [sys.executable, "-B", "-m", "bootstrap.native_package_to_rust",
            "--reader", reader, "--kernel", kernel]
    if launcher is not None:
        argv.extend(["--launcher", launcher])
    run.environment["PYTHONPATH"] = str(TOOLS)

    def invoke(label, *, snapshot=None, interface=None, signature=None, fields_sha256=None, error=None):
        receipt = run.root / f"{label}.json"
        result = run.command(label, *argv, "--snapshot-id", snapshot or pins["snapshot_id"],
                             "--signature-pin", signature or pins["signature_pin"],
                             "--fields-sha256", fields_sha256 or pins["fields_sha256"],
                             "--evidence", receipt, package, interface or pins["interface"],
                             exit_status=int(error is not None))
        if error is not None:
            require(not result.stdout and result.stderr.startswith(error) and not receipt.exists(),
                    f"{label}: rejected input produced output or a success receipt")
            return
        require(not result.stderr and receipt.is_file(), f"{label}: missing clean output or receipt")
        verify_receipt(json.loads(receipt.read_bytes()), pins, package, reader, kernel, result.stdout, launcher)
        return result.stdout

    invoke("wrong-snapshot", snapshot="0" * 64, error=b"snapshot: exited with status 1\n")
    invoke("absent-interface", interface=pins["interface"].rsplit(".", 1)[0] + ".absent",
           error=b"resolve: exited with status 1\n")
    if expect_missing:
        invoke("missing-export", error=b"FieldExportUnavailable:")
        return "verified-missing-provider-export"

    first = invoke(name)
    repeated = invoke(f"{name}-repeat")
    require(first == repeated, "native Rust output is not repeatable")
    if fixture == RECORD_FIXTURE:
        invoke("wrong-fields", fields_sha256="0" * 64,
               error=b"selected-fields: bytes differ from declared SHA-256\n")
    invoke("wrong-signature", signature="0" * 64, error=b"FieldExportUnavailable:")
    for label, impl, contract in (
        ("wrong-implementation", "0" * 64, pins["contract_pin"]),
        ("wrong-contract", pins["implementation_pin"], "0" * 64),
    ):
        rejected = run.command(
            label, reader, "selected-fields", package, pins["interface"], pins["snapshot_id"],
            impl, contract, pins["signature_pin"], exit_status=1,
        )
        require(not rejected.stdout and not rejected.stderr, f"{label}: unexpected provider output")
    if fixture == RECORD_FIXTURE:
        fields = run.command("export-projector-control", reader, "selected-fields", package,
                             pins["interface"], pins["snapshot_id"], pins["implementation_pin"],
                             pins["contract_pin"], pins["signature_pin"])
        require(not fields.stderr and sha256(fields.stdout) == pins["fields_sha256"],
                "projector control did not receive the admitted fields")
        refused = run.command("projector-wrong-implementation", kernel, "project-guard",
                              "0" * 64, pins["contract_pin"], pins["signature_pin"],
                              stdin_path=run.root / "export-projector-control.stdout", exit_status=1)
        require(not refused.stdout and not refused.stderr, "unexpected projector refusal output")
    oracle = run.oracle(name, first, fixture / "oracle.rs")
    binary = run.root / f"{name}-oracle"
    run.build("build-oracle", rustc, linker, oracle, binary)
    result = run.command("run-oracle", binary)
    require(not result.stdout and not result.stderr, "unexpected runtime oracle output")
    mode = "-saved-launch" if launcher is not None else ""
    return f"native-{name}{mode}-provider-proof"


def check_validator(run, packages, reader, kernel, rustc, linker, emitter_snapshot=None):
    pins = native_validator.fixture_pins(emitter_snapshot)
    roles = pins["roles"]
    with_emitter = emitter_snapshot is not None
    ordered_roles = native_validator.selected_roles(with_emitter)
    scope = "native-validator-emitter" if with_emitter else "native-validator"
    output_pin = "combined_rust_sha256" if with_emitter else "rust_sha256"
    run.environment["PYTHONPATH"] = str(TOOLS)
    argv = [sys.executable, "-B", "-m", "bootstrap.native_validator", "--reader", reader, "--kernel", kernel]
    if with_emitter:
        argv.extend(["--emitter-snapshot", emitter_snapshot])
    artifacts = {"reader": native_artifact(reader), "kernel": native_artifact(kernel)}
    outputs = []
    for label in ("validator", "validator-repeat"):
        receipt_path = run.root / f"{label}.json"
        result = run.command(label, *argv, "--evidence", receipt_path, packages)
        receipt = json.loads(receipt_path.read_bytes())
        require(not result.stderr and receipt["scope"] == f"{scope}-package-to-rust",
                "invalid validator driver receipt")
        require(receipt["artifacts"] == artifacts, "validator executable identities differ")
        require(receipt["rust_sha256"] == sha256(result.stdout) == pins[output_pin],
                "validator Rust differs from fixture")
        commands = receipt["commands"]
        count = len(ordered_roles)
        require(len(commands) == count * 5, "validator receipt stage count differs")
        for index, role in enumerate(ordered_roles):
            expected = roles[role]
            selection = receipt["selections"][role]
            for key in ("interface", "snapshot_id", *native_validator.PIN_NAMES):
                require(selection[key] == expected[key], f"{role}: receipt {key} differs")
            package = packages / role
            require(selection["package"] == str(package) and selection["package_files"] == input_files(package),
                    f"{role}: receipt package bytes differ")
            admission = commands[index * 4:index * 4 + 4]
            private = admission[0]["argv"][2]
            identity = [expected[key] for key in native_validator.PIN_NAMES]
            reader_args = [
                [str(reader), "package", private],
                [str(reader), "snapshot", private, expected["snapshot_id"]],
                [str(reader), "resolve", private, expected["interface"]],
                [str(reader), "selected-fields", private, expected["interface"], expected["snapshot_id"], *identity],
            ]
            require([step["argv"] for step in admission] == reader_args, f"{role}: reader command differs")
            projected = commands[count * 4 + index]
            require(projected["argv"] == native_validator.projection_args(kernel, role, roles),
                    f"{role}: projector arguments differ")
            require(admission[-1]["stdout_sha256"] == projected["stdin_sha256"] == expected["fields_sha256"],
                    f"{role}: projector and provider fields differ")
            require(projected["stdout_sha256"] == expected["rust_sha256"], f"{role}: Rust module differs")
        require(all(step["exit"] == 0 and step["stderr_sha256"] == sha256(b"") for step in commands),
                "validator receipt recorded an unsuccessful stage")
        outputs.append(result.stdout)
    require(outputs[0] == outputs[1], "validator Rust emission is not repeatable")

    wrong_packages = run.root / "wrong-validator-packages"
    wrong_packages.mkdir()
    for role in ordered_roles:
        shutil.copytree(packages / ("offset" if role == "validate" else role), wrong_packages / role)
    failed_receipt = run.root / "wrong-validator-snapshot.json"
    rejected = run.command("wrong-validator-snapshot", *argv, "--evidence", failed_receipt,
                           wrong_packages, exit_status=1)
    require(not rejected.stdout and rejected.stderr == b"snapshot: exited with status 1\n"
            and not failed_receipt.exists(), "wrong validator snapshot produced output or success evidence")


    def reject_projector_pin(role, label, index):
        selected = roles[role]
        identity = [selected[key] for key in native_validator.PIN_NAMES]
        export = f"export-{label}"
        fields = run.command(export, reader, "selected-fields", packages / role,
                             selected["interface"], selected["snapshot_id"], *identity)
        require(not fields.stderr and sha256(fields.stdout) == selected["fields_sha256"],
                f"{label}: control received different fields")
        args = native_validator.projection_args(kernel, role, roles)
        args[index] = "0" * 64
        rejected = run.command(label, *args, stdin_path=run.root / f"{export}.stdout", exit_status=1)
        require(not rejected.stdout and not rejected.stderr, f"{label}: unexpected projector output")

    reject_projector_pin("validate", "wrong-validator-helper", -2)
    frame_cases = native_validator.FIXTURE / "oracle.rs"
    if with_emitter:
        reject_projector_pin("emit", "wrong-emitter-builtin", -2)
        reject_projector_pin("emit", "wrong-emitter-stdlib", -1)
        test_input = outputs[0] + b"\n" + frame_cases.read_bytes()
        oracle = run.oracle("validator", test_input, native_validator.FIXTURE / "emitter-oracle.rs")
    else:
        test_input = outputs[0] + b"\nfn main() { check_frames(); }\n"
        oracle = run.oracle("validator", test_input, frame_cases)
    binary = run.root / "validator-oracle"
    run.build("build-oracle", rustc, linker, oracle, binary)
    if with_emitter:
        for case in ("scalar", "guard", "truncated"):
            frame = run.root / f"{case}.frame"
            frame.write_bytes(bytes.fromhex((native_validator.FIXTURE / f"{case}.hex").read_text()))
            expected_exit = int(case == "truncated")
            native = run.command(f"seed-kernel-{case}", kernel, stdin_path=frame, exit_status=expected_exit)
            projected = run.command(f"projected-kernel-{case}", binary, stdin_path=frame, exit_status=expected_exit)
            require(not native.stderr and not projected.stderr, f"{case}: unexpected diagnostic")
            require(native.stdout == projected.stdout and bool(native.stdout) != bool(expected_exit),
                    f"{case}: projected Rust or rejection differs from the seed-built kernel")
    else:
        result = run.command("run-oracle", binary)
        require(not result.stdout and not result.stderr, "unexpected validator oracle output")
    return f"{scope}-provider-proof"


def prove(args):
    require(args.emitter_snapshot is None or args.validator_fixtures,
            "--emitter-snapshot requires --validator-fixtures")
    with_emitter = args.emitter_snapshot is not None
    if with_emitter:
        require(PIN.fullmatch(args.emitter_snapshot), "--emitter-snapshot requires a lowercase SHA-256 pin")
    require(re.fullmatch(r"[0-9a-f]{40}", args.reader_revision),
            "--reader-revision requires a full lowercase Git SHA")
    require(PIN.fullmatch(args.reader_snapshot), "--reader-snapshot requires a lowercase SHA-256 pin")
    checkout = args.checkout.resolve(strict=True)
    require(checkout == TOOLS.parent, "--checkout must contain this proof runner")
    run = Run(args.output.resolve(), args.cargo_home.resolve(strict=True))
    git = executable(Path("/usr/bin/git"))
    checkout_status = run.command("checkout-status", git, "-C", checkout, "status", "--porcelain")
    require(not checkout_status.stdout, "checkout must be clean")
    checkout_head = run.command("checkout-head", git, "-C", checkout, "rev-parse", "HEAD").stdout.decode().strip()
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
    run.environment.update({
        "RUSTC": str(rustc), "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER": str(linker),
        "Z3": str(z3), "CARGO_INCREMENTAL": "0", "CARGO_PROFILE_DEV_DEBUG": "0",
        "RUSTC_WRAPPER": "", "RUSTC_WORKSPACE_WRAPPER": "",
    })

    sources = run.root / "sources"
    sources.mkdir()
    archive(run, git, checkout, "seed", SEED, sources, (
        seed_suite.SEED_MANIFEST.parent, *seed_suite.SEED_SOURCES,
        *(seed_suite.PACKAGES / name for name in (*seed_suite.DEPENDENCIES, "bootstrap_scalar")),
    ))
    archive(run, git, checkout, "reader", args.reader_revision, sources,
            (seed_suite.PACKAGES / "bootstrap_spg_framing",))
    fixture = RECORD_FIXTURE if args.record_offset else FIXTURE
    fixture_packages = None
    if args.validator_fixtures:
        fixture = native_validator.FIXTURE
        fixture_packages = args.validator_fixtures.resolve(strict=True)
    source_inputs = {str(path): input_files(path) for path in (sources, fixture)}
    if fixture_packages is not None:
        source_inputs.update({str(fixture_packages / role): input_files(fixture_packages / role)
                              for role in native_validator.selected_roles(with_emitter)})
    seed = run.root / "llmlang-stage0"
    seed_build_receipt = None
    if args.seed_receipt:
        seed_build_receipt = reuse_seed(args.seed_receipt.resolve(strict=True), sources, tools, seed)
    else:
        target = args.cargo_target.resolve() if args.cargo_target else run.root / "seed-target"
        require(sources not in target.parents and target != sources,
                "Cargo target must be outside the archived sources")
        target.mkdir(mode=0o700)
        run.command("build-seed", cargo, "build", "--offline", "--locked", "--manifest-path",
                    sources / seed_suite.SEED_MANIFEST, "--target", TARGET, "--target-dir", target,
                    "--bin", "llmlang-stage0")
        shutil.copy2(target / TARGET / "debug" / "llmlang-stage0", seed)
    newer_kernel = args.record_offset or fixture_packages is not None
    kernel_revision = RECORD_KERNEL if newer_kernel else SEED
    kernel_snapshot = RECORD_KERNEL_SNAPSHOT if newer_kernel else KERNEL_SNAPSHOT
    if with_emitter:
        kernel_revision = native_validator.EMITTER_KERNEL
        kernel_snapshot = native_validator.EMITTER_KERNEL_SNAPSHOT
    kernel_sources = sources
    if newer_kernel:
        kernel_sources = run.root / "record-kernel-sources"
        kernel_sources.mkdir()
        archive(run, git, checkout, "record-kernel", kernel_revision, kernel_sources,
                (seed_suite.PACKAGES / "bootstrap_scalar",))
        source_inputs[str(kernel_sources)] = input_files(kernel_sources)
    snapshots = seed_suite.SNAPSHOTS | {
        "bootstrap_scalar": kernel_snapshot, "bootstrap_spg_framing": args.reader_snapshot,
    }
    bundles = {name: run.root / f"{name}-bundle" for name in ("reader", "kernel")}
    for role, name in (("reader", "bootstrap_spg_framing"), ("kernel", "bootstrap_scalar")):
        entry = kernel_sources if role == "kernel" else sources
        seed_suite.write_bundle(bundles[role], sources, name, seed_suite.HOSTED,
                                snapshots=snapshots, entry_sources=entry)
    source_inputs.update({str(path): input_files(path) for path in bundles.values()})
    stage0_artifact = native_artifact(seed)
    reader, reader_record = build_program(run, seed, bundles["reader"], "reader", rustc, linker)
    kernel, kernel_record = build_program(run, seed, bundles["kernel"], "kernel", rustc, linker)
    if fixture_packages is None:
        result = check_driver(run, reader, kernel, rustc, linker, args.expect_missing_export, fixture)
        fixture_label = "record_offset" if args.record_offset else "guard"
        fixture_pins = json.loads((fixture / "pins.json").read_bytes())
    else:
        result = check_validator(run, fixture_packages, reader, kernel, rustc, linker, args.emitter_snapshot)
        fixture_label = "validator"
        fixture_pins = native_validator.fixture_pins(args.emitter_snapshot)

    require(tools == {str(path): digest(path) for path in (git, rustc, cargo, linker, z3)},
            "host tools changed during the proof")
    require(reader_record["sha256"] == digest(reader) and kernel_record["sha256"] == digest(kernel),
            "generated executable changed during the proof")
    require(stage0_artifact == native_artifact(seed), "Stage 0 executable changed during the proof")
    require(all(files == input_files(Path(path)) for path, files in source_inputs.items()),
            "archived source or fixture bytes changed during the proof")
    evidence = run.root / ("missing-export-evidence.json" if args.expect_missing_export else "evidence.json")
    evidence.write_text(json.dumps({
        "scope": result,
        "checkout_head": checkout_head,
        "seed_revision": SEED,
        "seed_build_receipt": seed_build_receipt,
        "reader_revision": args.reader_revision,
        "kernel_revision": kernel_revision,
        "source_inputs": source_inputs,
        "host_tools": tools,
        "artifacts": {"stage0": stage0_artifact, "reader": reader_record, "kernel": kernel_record},
        fixture_label: fixture_pins,
        "commands": run.commands,
    }, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    return result, evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "toolchain-bin", "cargo-home", "linker", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("reader-revision", "reader-snapshot", "linker-sha256", "z3-sha256"):
        parser.add_argument(f"--{name}", required=True)
    seed = parser.add_mutually_exclusive_group()
    seed.add_argument("--cargo-target", type=Path, help="fresh external Cargo build directory")
    seed.add_argument("--seed-receipt", type=Path, help="reuse a Stage 0 binary from a matching clean proof")
    parser.add_argument("--emitter-snapshot",
                        help="also prove the own emitter from this exact published SPG snapshot")
    profile = parser.add_mutually_exclusive_group()
    profile.add_argument("--validator-fixtures", type=Path,
                         help="prove the validator closure using five prepared exact packages")
    profile.add_argument("--record-offset", action="store_true",
                         help="prove the kernel's own bounded record-offset function")
    profile.add_argument("--expect-missing-export", action="store_true",
                        help="qualify only the fail-closed behavior of a reader without field export")
    try:
        scope, receipt = prove(parser.parse_args())
    except (BootstrapError, OSError, ValueError, KeyError, IndexError, tarfile.TarError) as exc:
        print(exc, file=sys.stderr)
        return 1
    print(f"{scope}. Evidence: {receipt}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
