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
ENTRY_REVISION = "57235debb158ea330da22c98fd000dab9c65963a"
ENTRY_TREE = "f9fa2ef90a388130792f174a2389d3cf370b0112"
ENTRY_SNAPSHOT = "905cb366e50d90a924133b7a9da0a4282150ba2082ef124b0a5b1dd29eacba93"
NET_REVISION = "59732e043ee8d20d2024aad8f5274ace8863fa15"
NET_TREE = "4d07959ed478afec1c02c8f700e27b4964164a09"
NET_SNAPSHOT = "ce0d0c0b10c25024a6aa918986f54020d49b12c745beb1ea5464ea5382ab7f8c"
SCAN_REVISION = "6c7230836efe64fe04c82072f04636be83942c6d"
SCAN_TREE = "176d76ea3403d72c343aedd25f74127fc6b9f1c9"
SCAN_SNAPSHOT = "755e858a96f93ea6d2457b91096e469887d3d8b6dfed1c8f491cb7d20451cd58"
PROJECTOR_REVISION = "77c234a5bfedbaeb95de3520bf6735f345b2eb0a"
PROJECTOR_TREE = "fd1b6856537d3442d1c211d1d5a36b4c9d4e7838"
PROJECTOR_SNAPSHOT = "084ad95c711128a72a86eed0c5917af097be3723a266d5499237eb6bb1c6f3a0"
DISPATCH_REVISION = "fb587274bde200c462db2ff2cacdd25fd4098f7b"
DISPATCH_TREE = "45e67021fc940288d39cedc54ad9c3cd744fb19e"
DISPATCH_SNAPSHOT = "a464fc9e37200ef96f923aac7ebcca3d9778d30bacacbb5e42c1401d321b37f8"
CHECKER_REVISION = "cb4cebb62c554adf10fca660d560b7694b5a69b8"
CHECKER_TREE = "d4e712a62f68102433c36a3e80a29b4f61097919"
CHECKER_SNAPSHOT = "4a08cb8219d370f20832d0bbe219dc69154eeca812798b84b04a55edb77f4585"
LOWERER_REVISION = "c4fcd134c24bfb78ab421ee99313b4bfae37500d"
LOWERER_TREE = "8aaa3463ae61216aff6f4948d3b9c5941eec5dc0"
LOWERER_SNAPSHOT = "47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37"
PRODUCER_REVISION = "5a95f3af4a00548e2e7c38e25a858613a85eacc2"
PRODUCER_TREE = "0c362ab7fd70b6cbef755b22215823e8d951055f"
CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
BINDINGS = {
    "bootstrap_scalar.main": "b1deebc6be8ed05309aa9b255bc7189d03c77e638605d46f1c622f37aa29db37",
    "bootstrap_scalar.run_frame": "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45",
}


def kernel_profile(proved):
    key = (proved["kernel_revision"], proved["kernel_tree"], proved["kernel_snapshot"])
    if key == (REVISION, TREE, SNAPSHOT):
        return BINDINGS
    entries = {
        (ENTRY_REVISION, ENTRY_TREE, ENTRY_SNAPSHOT):
            "c812750ee247cd3ed79af3f5acdff6216bfed686aff15e9242842e2e3d79690f",
        (NET_REVISION, NET_TREE, NET_SNAPSHOT):
            "2d73315b874ab8a06c888853065f1054c04448fb3ac8f26f7a5a3ea1511581d3",
        (SCAN_REVISION, SCAN_TREE, SCAN_SNAPSHOT):
            "3862ebbc2d32575c07d3bb73f795e5dd317a18865167c588aac463a4575c9caa",
        (PROJECTOR_REVISION, PROJECTOR_TREE, PROJECTOR_SNAPSHOT):
            "9f0bd5a2124539f644f7a4c0d80376213e6f38a72f0e13bb45d50bae474e7ac8",
        (DISPATCH_REVISION, DISPATCH_TREE, DISPATCH_SNAPSHOT):
            "e6054da4d1d45d312b11442e8966af0a2af7f3ff20d7e80da1881d6f51205cfe",
        (CHECKER_REVISION, CHECKER_TREE, CHECKER_SNAPSHOT):
            "696cad9e6f21082bfcbd6c6089962a3950a3c76cd5cb347a0dfc96c0b44c0e71",
        (LOWERER_REVISION, LOWERER_TREE, LOWERER_SNAPSHOT):
            "d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb",
    }
    require(key in entries, "unsupported offline compiler kernel bundle")
    return BINDINGS | {"bootstrap_scalar.main": entries[key]}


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
    bindings = kernel_profile(proved)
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
    run.environment["Z3"] = str(tools["z3"])
    reuse = None
    if args.reuse_stage0_receipt:
        path = args.reuse_stage0_receipt.resolve(strict=True)
        prior_hash = digest(path)
        old = json.loads(path.read_bytes())
        require(old["scope"] == "offline-multi-binding-validator-seed" and not old.get("stage0_reuse")
                and old["producer_revision"] == PRODUCER_REVISION and old["producer_tree"] == PRODUCER_TREE
                and old["host_tools"] == digests, "saved Stage 0 provenance differs")
        verify_stage0_build(old, path.parent)
        offline_build = old["offline_build"]
        require(offline_build["sources"] == source_inputs, "saved Stage 0 source archive differs")
        stage0 = run.root / "llmlang-stage0"
        shutil.copy2(old["producer"]["path"], stage0)
        producer = native_artifact(stage0)
        require(producer["sha256"] == old["producer"]["sha256"] and digest(path) == prior_hash,
                "copied Stage 0 or its receipt differs")
        reuse = {"path": str(path), "sha256": prior_hash}
    else:
        target = args.cargo_target.resolve()
        target.mkdir(mode=0o700, exist_ok=args.reuse_cargo_target)
        require(not (target / "debug" / "llmlang-stage0").exists(),
                "the offline target already contains a Stage 0 executable")
        run.environment.update({
            "RUSTC": str(tools["rustc"]), "CARGO_INCREMENTAL": "0", "CARGO_PROFILE_DEV_DEBUG": "0",
            "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER": str(tools["linker"]),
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
        offline_build = {"argv": build, "exit": built.returncode, "sources": source_inputs, "attempts": attempts}
    selection_path = run.root / "bindings.json"
    write_json(selection_path, selection(bindings))
    rust = run.root / "kernel.rs"
    repeat = run.root / "kernel-repeat.rs"
    for label, path in (("offline-emit", rust), ("offline-emit-repeat", repeat)):
        result = run.command(label, stage0, bundle, "--binding-selection", selection_path)
        require(result.stdout.strip() and not result.stderr, "offline Stage 0 did not emit clean Rust")
        path.write_bytes(result.stdout)
    invalid = run.root / "wrong-bindings.json"
    write_json(invalid, selection(bindings | {"bootstrap_scalar.main": "0" * 64}))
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
        "kernel_revision": proved["kernel_revision"], "kernel_snapshot": proved["kernel_snapshot"],
        "bundle_files": proved["source_inputs"][str(bundle)], "bindings": selection(bindings),
        "kernel_rust_sha256": check_equal(rust, repeat), "kernel_rust": str(rust),
        "offline_build": offline_build, "stage0_reuse": reuse,
        "host_tools": digests, "commands": run.commands,
    })
    return receipt


def verify_stage0_build(receipt, root):
    build = receipt["offline_build"]
    require(build["exit"] == 0 and "--offline" in build["argv"] and "--locked" in build["argv"]
            and build["argv"][-2:] == ["--bin", "llmlang-stage0"]
            and build["sources"] == input_files(root / "stage0-source"),
            "offline seed build or inputs differ")
    producer = receipt["producer"]
    require(native_artifact(Path(producer["path"])) == producer, "offline producer executable changed")


def verify_seed(path, bundle_path, host_tools):
    receipt = json.loads(path.read_bytes())
    require(receipt["scope"] == "offline-multi-binding-validator-seed"
            and receipt.get("host_sqlite_archive") is None
            and receipt["producer_revision"] == PRODUCER_REVISION and receipt["producer_tree"] == PRODUCER_TREE,
            "unexpected offline seed provenance")
    _, bundle, proved = verify_bundle(bundle_path)
    bindings = kernel_profile(proved)
    require(receipt["kernel_revision"] == proved["kernel_revision"]
            and receipt["kernel_snapshot"] == proved["kernel_snapshot"]
            and receipt["bundle_files"] == proved["source_inputs"][str(bundle)]
            and receipt["bindings"] == selection(bindings), "offline seed bundle or binding pins differ")
    require(all(proved["host_tools"].get(path) == sha for path, sha in receipt["host_tools"].items())
            and all(receipt["host_tools"].get(path) == sha for path, sha in host_tools.items()),
            "offline seed host tools differ")
    verify_stage0_build(receipt, path.parent)
    producer = receipt["producer"]
    if reuse := receipt.get("stage0_reuse"):
        original = Path(reuse["path"])
        require(digest(original) == reuse["sha256"], "original offline build receipt changed")
        prior = json.loads(original.read_bytes())
        verify_stage0_build(prior, original.parent)
        require(prior["offline_build"] == receipt["offline_build"]
                and prior["producer"]["sha256"] == producer["sha256"],
                "reused Stage 0 differs from original build")
    commands = receipt["commands"]
    emissions = [step for step in commands if step["name"] in ("offline-emit", "offline-emit-repeat")]
    expected_argv = [producer["path"], str(bundle), "--binding-selection", str(path.parent / "bindings.json")]
    require(len(emissions) == 2
            and all(step["argv"] == expected_argv and step["exit"] == 0
                    and step["stdout_sha256"] == receipt["kernel_rust_sha256"] for step in emissions)
            and json.loads((path.parent / "bindings.json").read_bytes()) == selection(bindings),
            "offline seed lacks exact repeated source emission")
    rejected = [step for step in commands if step["name"] == "wrong-main-binding"]
    wrong_file = path.parent / "wrong-bindings.json"
    require(len(rejected) == 1 and rejected[0]["exit"] == 1 and rejected[0]["stdout_sha256"] == sha256(b"")
            and rejected[0]["argv"] == [*expected_argv[:-1], str(wrong_file)]
            and json.loads(wrong_file.read_bytes()) == selection(bindings | {"bootstrap_scalar.main": "0" * 64}),
            "offline seed lacks the wrong-main binding refusal")
    rust = (path.parent / "kernel.rs").read_bytes()
    require(str(path.parent / "kernel.rs") == receipt["kernel_rust"]
            and sha256(rust) == receipt["kernel_rust_sha256"] == digest(path.parent / "kernel-repeat.rs"),
            "offline seed Rust changed")
    return rust, receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "bundle-receipt", "output", "cargo-home",
                 "cargo", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    producer = parser.add_mutually_exclusive_group(required=True)
    producer.add_argument("--cargo-target", type=Path)
    producer.add_argument("--reuse-stage0-receipt", type=Path,
                          help="reuse the same verified offline Rust Stage 0 for a newly pinned kernel")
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
