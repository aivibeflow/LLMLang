"""Build the pinned native provider path and check the own-guard CLI."""

import argparse
import io
import json
from pathlib import Path
import re
import shutil
import sys
import tarfile

from bootstrap import seed_suite
from bootstrap.native_package_to_rust import PIN, sha256
from bootstrap_conformance import (
    BootstrapError, Run, RUST_COMMIT, RUST_VERSION, TARGET, Z3_VERSION, check_equal,
    digest, executable, input_files, native_artifact, require,
)

SEED = "24ae2b77297e7eb0850f3a073db3b93af08218c4"
KERNEL_SNAPSHOT = "35207dc22dadfe56ed3e42f3ed7f700aa4b56acdbb957261a4814071a887378f"
FIXTURE = Path(__file__).resolve().with_name("provider-guard")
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


def verify_receipt(receipt, pins, package, reader, kernel, rust):
    require(receipt["scope"] == "native-guard-package-to-rust", "unexpected driver scope")
    require(receipt["package"] == str(package), "driver used different package")
    for key in ("interface", "snapshot_id", "implementation_pin", "contract_pin", "signature_pin"):
        require(receipt[key] == pins[key], f"driver {key} differs from fixture")
    require(receipt["package_files"] == input_files(package), "driver package bytes differ")
    require(receipt["artifacts"] == {"reader": native_artifact(reader), "kernel": native_artifact(kernel)},
            "driver executable identities differ")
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
        [str(kernel)],
    ]
    require([command["argv"] for command in commands] == arguments, "driver invoked different arguments")
    empty = sha256(b"")
    require(all(command["exit"] == 0 and command["stderr_sha256"] == empty for command in commands),
            "driver recorded a failed stage")
    require(commands[2]["stdout_sha256"] == sha256(f"{impl}\n{contract}\n".encode("ascii")),
            "resolved pins differ")
    require(commands[3]["stdout_sha256"] == pins["fields_sha256"] == commands[4]["stdin_sha256"],
            "exported fields differ from the projector input or fixture")
    require(commands[4]["stdout_sha256"] == commands[5]["stdin_sha256"], "kernel LSX input differs")
    require(commands[5]["stdout_sha256"] == sha256(rust) == pins["rust_sha256"],
            "kernel Rust output differs")


def reuse_seed(receipt_path, sources, tools, output):
    receipt = json.loads(receipt_path.read_bytes())
    require(receipt["scope"] in ("verified-missing-provider-export", "native-guard-provider-proof")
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


def check_driver(run, reader, kernel, rustc, linker, expect_missing):
    pins = json.loads((FIXTURE / "pins.json").read_bytes())
    package = FIXTURE / "package"
    argv = [sys.executable, "-B", "-m", "bootstrap.native_package_to_rust",
            "--reader", reader, "--kernel", kernel,
            "--fields-sha256", pins["fields_sha256"]]
    run.environment["PYTHONPATH"] = str(TOOLS)

    def invoke(label, *, snapshot=None, interface=None, signature=None, error=None):
        receipt = run.root / f"{label}.json"
        result = run.command(label, *argv, "--snapshot-id", snapshot or pins["snapshot_id"],
                             "--signature-pin", signature or pins["signature_pin"],
                             "--evidence", receipt, package, interface or pins["interface"],
                             exit_status=int(error is not None))
        if error is not None:
            require(not result.stdout and result.stderr.startswith(error) and not receipt.exists(),
                    f"{label}: rejected input produced output or a success receipt")
            return
        require(not result.stderr and receipt.is_file(), f"{label}: missing clean output or receipt")
        verify_receipt(json.loads(receipt.read_bytes()), pins, package, reader, kernel, result.stdout)
        return result.stdout

    invoke("wrong-snapshot", snapshot="0" * 64, error=b"snapshot: exited with status 1\n")
    invoke("absent-interface", interface="scalar_own_guard_fixture.absent",
           error=b"resolve: exited with status 1\n")
    if expect_missing:
        invoke("missing-export", error=b"FieldExportUnavailable:")
        return "verified-missing-provider-export"

    first = invoke("guard")
    repeated = invoke("guard-repeat")
    require(first == repeated, "native guard output is not repeatable")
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
    oracle = run.oracle("guard", first, FIXTURE / "oracle.rs")
    binary = run.root / "guard-oracle"
    run.build("build-oracle", rustc, linker, oracle, binary)
    result = run.command("run-oracle", binary)
    require(not result.stdout and not result.stderr, "unexpected guard oracle output")
    return "native-guard-provider-proof"


def prove(args):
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
    source_inputs = {str(path): input_files(path) for path in (sources, FIXTURE)}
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
    snapshots = seed_suite.SNAPSHOTS | {
        "bootstrap_scalar": KERNEL_SNAPSHOT, "bootstrap_spg_framing": args.reader_snapshot,
    }
    bundles = {name: run.root / f"{name}-bundle" for name in ("reader", "kernel")}
    for role, name in (("reader", "bootstrap_spg_framing"), ("kernel", "bootstrap_scalar")):
        seed_suite.write_bundle(bundles[role], sources, name, seed_suite.HOSTED, snapshots=snapshots)
    source_inputs.update({str(path): input_files(path) for path in bundles.values()})
    stage0_artifact = native_artifact(seed)
    reader, reader_record = build_program(run, seed, bundles["reader"], "reader", rustc, linker)
    kernel, kernel_record = build_program(run, seed, bundles["kernel"], "kernel", rustc, linker)
    result = check_driver(run, reader, kernel, rustc, linker, args.expect_missing_export)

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
        "source_inputs": source_inputs,
        "host_tools": tools,
        "artifacts": {"stage0": stage0_artifact, "reader": reader_record, "kernel": kernel_record},
        "guard": json.loads((FIXTURE / "pins.json").read_bytes()),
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
    parser.add_argument("--expect-missing-export", action="store_true",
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
