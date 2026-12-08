"""Build the pinned offline Rust seed and emit the multi-binding validator kernel."""

import argparse
import json
import shutil
from pathlib import Path
import subprocess
import sys

from bootstrap.native_launch_producer import archive
from bootstrap.native_source_bundle import verify_bundle
from bootstrap.native_package_to_rust import sha256
from bootstrap.seed_suite import SEED_MANIFEST, SEED_SOURCES
from bootstrap_conformance import BootstrapError, Run, check_equal, digest, executable, input_files, native_artifact, require


REVISION = "c8298b23db9e15d996271d31e2bd8bbd71ef6526"
TREE = "8bcd673689fb82ffb39da77844c70a980112b44b"
SNAPSHOT = "c8a8456aa79023aefa9f9afeacc8dcb8ed9ec326c83fd3aa5710c439a03aa81d"
PRODUCER_REVISION = "5a95f3af4a00548e2e7c38e25a858613a85eacc2"
PRODUCER_TREE = "0c362ab7fd70b6cbef755b22215823e8d951055f"
CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
BINDINGS = {
    "bootstrap_scalar.main": "b1deebc6be8ed05309aa9b255bc7189d03c77e638605d46f1c622f37aa29db37",
    "bootstrap_scalar.run_frame": "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45",
}


def selection(bindings):
    return {
        "entry_point": "bootstrap_scalar.main",
        "bindings": [{"interface": name, "implementation": implementation, "required_contract": CONTRACT}
                     for name, implementation in bindings.items()],
    }


def write_json(path, data):
    path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def prepare(args):
    _, bundle, proved = verify_bundle(args.bundle_receipt.resolve(strict=True))
    require((proved["kernel_revision"], proved["kernel_tree"], proved["kernel_snapshot"]) == (REVISION, TREE, SNAPSHOT),
            "expected the published recursive-validator bundle")
    tools = {key: executable(getattr(args, key)) for key in ("cargo", "rustc", "linker", "z3")}
    digests = {str(path): digest(path) for path in tools.values()}
    require(all(proved["host_tools"].get(path) == sha for path, sha in digests.items()),
            "offline Stage 0 host tools differ from the authenticated bundle tools")
    run = Run(args.output.resolve(), args.cargo_home.resolve(strict=True))
    checkout = args.checkout.resolve(strict=True)
    tree = run.command("producer-tree", "/usr/bin/git", "-C", checkout, "rev-parse",
                       f"{PRODUCER_REVISION}^{{tree}}").stdout.decode().strip()
    require(tree == PRODUCER_TREE, "published offline Stage 0 tree differs")
    source = run.root / "stage0-source"
    source.mkdir()
    archive(checkout, PRODUCER_REVISION, (SEED_MANIFEST.parent, *SEED_SOURCES), source)
    source_inputs = input_files(source)
    target = args.cargo_target.resolve()
    target.mkdir(mode=0o700, exist_ok=args.reuse_cargo_target)
    require(not (target / "debug" / "llmlang-stage0").exists(),
            "the offline target already contains a Stage 0 executable")
    run.environment.update({
        "RUSTC": str(tools["rustc"]), "CARGO_INCREMENTAL": "0", "CARGO_PROFILE_DEV_DEBUG": "0",
        "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER": str(tools["linker"]), "Z3": str(tools["z3"]),
    })
    build = [str(tools["cargo"]), "build", "--offline", "--locked", "--jobs", "1",
             "--manifest-path", str(source / SEED_MANIFEST), "--target-dir", str(target), "--bin", "llmlang-stage0"]
    write_json(run.root / "offline-build-attempt.json", {
        "producer_revision": PRODUCER_REVISION, "source_tree": tree, "host_tools": digests,
        "argv": build, "source_inputs": source_inputs,
    })
    attempts = []
    for attempt in range(1, args.cargo_attempts + 1):
        out = run.root / f"cargo-{attempt}.stdout"
        err = run.root / f"cargo-{attempt}.stderr"
        with out.open("wb") as stdout, err.open("wb") as stderr:
            built = subprocess.run(build, cwd=run.root, env=run.environment, stdin=subprocess.DEVNULL,
                                   stdout=stdout, stderr=stderr, timeout=540)
        attempts.append({"exit": built.returncode, "stdout_sha256": digest(out), "stderr_sha256": digest(err)})
        killed = b"SIGKILL" in err.read_bytes() or b"Killed signal terminated" in err.read_bytes()
        if built.returncode == 0 or not killed:
            break
    require(built.returncode == 0, f"offline Stage 0 build failed, see {err}")
    built_stage0 = target / "debug" / "llmlang-stage0"
    stage0 = run.root / "llmlang-stage0"
    shutil.copy2(built_stage0, stage0)
    producer = native_artifact(stage0)
    require(producer["sha256"] == digest(built_stage0), "saved Stage 0 executable differs from Cargo output")
    selection_path = run.root / "bindings.json"
    write_json(selection_path, selection(BINDINGS))
    rust = run.root / "kernel.rs"
    repeat = run.root / "kernel-repeat.rs"
    for label, path in (("offline-emit", rust), ("offline-emit-repeat", repeat)):
        result = run.command(label, stage0, bundle, "--binding-selection", selection_path)
        require(result.stdout.strip() and not result.stderr, "offline Stage 0 did not emit clean Rust")
        path.write_bytes(result.stdout)
    invalid = run.root / "wrong-bindings.json"
    write_json(invalid, selection(BINDINGS | {"bootstrap_scalar.main": "0" * 64}))
    rejected = run.command("wrong-main-binding", stage0, bundle, "--binding-selection", invalid, exit_status=1)
    require(not rejected.stdout and b"selected binding pin mismatch" in rejected.stderr,
            "invalid binding did not fail closed")
    receipt = run.root / "offline-seed.json"
    require(producer == native_artifact(stage0) and source_inputs == input_files(source), "offline producer changed")
    require(digests == {path: digest(Path(path)) for path in digests}, "offline producer host tool changed")
    require(proved["source_inputs"][str(bundle)] == input_files(bundle), "kernel bundle changed during emission")
    write_json(receipt, {
        "scope": "offline-multi-binding-validator-seed",
        "producer_revision": PRODUCER_REVISION, "producer_tree": tree, "producer": producer,
        "kernel_revision": REVISION, "kernel_snapshot": SNAPSHOT,
        "bundle_files": proved["source_inputs"][str(bundle)], "bindings": selection(BINDINGS),
        "kernel_rust_sha256": check_equal(rust, repeat), "kernel_rust": str(rust),
        "offline_build": {"argv": build, "exit": built.returncode, "sources": source_inputs, "attempts": attempts},
        "host_tools": digests, "commands": run.commands,
    })
    return receipt


def verify_seed(path, bundle_path, host_tools):
    receipt = json.loads(path.read_bytes())
    require(receipt["scope"] == "offline-multi-binding-validator-seed"
            and receipt.get("host_sqlite_archive") is None
            and receipt["producer_revision"] == PRODUCER_REVISION and receipt["producer_tree"] == PRODUCER_TREE
            and receipt["kernel_revision"] == REVISION and receipt["kernel_snapshot"] == SNAPSHOT,
            "unexpected offline seed provenance")
    _, bundle, proved = verify_bundle(bundle_path)
    require(receipt["bundle_files"] == proved["source_inputs"][str(bundle)]
            and receipt["bindings"] == selection(BINDINGS), "offline seed bundle or binding pins differ")
    require(all(proved["host_tools"].get(path) == sha for path, sha in receipt["host_tools"].items())
            and all(receipt["host_tools"].get(path) == sha for path, sha in host_tools.items()),
            "offline seed host tools differ")
    build = receipt["offline_build"]
    require(build["exit"] == 0 and "--offline" in build["argv"] and "--locked" in build["argv"]
            and build["argv"][-2:] == ["--bin", "llmlang-stage0"]
            and build["sources"] == input_files(path.parent / "stage0-source"),
            "offline seed build or inputs differ")
    producer = receipt["producer"]
    require(native_artifact(Path(producer["path"])) == producer, "offline producer executable changed")
    commands = receipt["commands"]
    emissions = [step for step in commands if step["name"] in ("offline-emit", "offline-emit-repeat")]
    expected_argv = [producer["path"], str(bundle), "--binding-selection", str(path.parent / "bindings.json")]
    require(len(emissions) == 2
            and all(step["argv"] == expected_argv and step["exit"] == 0
                    and step["stdout_sha256"] == receipt["kernel_rust_sha256"] for step in emissions)
            and json.loads((path.parent / "bindings.json").read_bytes()) == selection(BINDINGS),
            "offline seed lacks exact repeated source emission")
    rejected = [step for step in commands if step["name"] == "wrong-main-binding"]
    wrong_file = path.parent / "wrong-bindings.json"
    require(len(rejected) == 1 and rejected[0]["exit"] == 1 and rejected[0]["stdout_sha256"] == sha256(b"")
            and rejected[0]["argv"] == [*expected_argv[:-1], str(wrong_file)]
            and json.loads(wrong_file.read_bytes()) == selection(BINDINGS | {"bootstrap_scalar.main": "0" * 64}),
            "offline seed lacks the wrong-main binding refusal")
    rust = (path.parent / "kernel.rs").read_bytes()
    require(str(path.parent / "kernel.rs") == receipt["kernel_rust"]
            and sha256(rust) == receipt["kernel_rust_sha256"] == digest(path.parent / "kernel-repeat.rs"),
            "offline seed Rust changed")
    return rust, receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "bundle-receipt", "output", "cargo-target", "cargo-home",
                 "cargo", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--cargo-attempts", type=int, choices=range(1, 6), default=1,
                        help="retry interrupted compiler subprocesses without changing the locked build")
    parser.add_argument("--reuse-cargo-target", action="store_true",
                        help="reuse dependency artifacts in a target without a Stage 0 executable")
    try:
        print(prepare(parser.parse_args()))
    except (BootstrapError, KeyError, OSError, ValueError, subprocess.SubprocessError) as exc:
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
