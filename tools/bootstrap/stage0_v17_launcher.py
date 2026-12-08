"""Build and verify the pinned v17 source-command handoff from archived inputs."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap import seed_suite
from bootstrap.native_provider_proof import archive
from bootstrap.stage0_v14_artifacts import (
    CONTRACT, FRAME, KERNEL, READER, REVISIONS, SNAPSHOTS, STDIO, build_seed,
    configure_compiler, elf_receipt,
)
from bootstrap.stage0_v14_launcher import ARCHIVE, STDIO_PACKAGE, pinned_file, save_receipt, stdio_input
from bootstrap_conformance import (
    BootstrapError, RUST_COMMIT, RUST_VERSION, TARGET, Z3_VERSION, Run, digest,
    executable, input_files, require,
)

V17 = "4f43fe264395233932d6cca431737b7cc0bc01de"
V16 = "c8298b23db9e15d996271d31e2bd8bbd71ef6526"
V17_SNAPSHOT = "28c5822b033f9c0636a000cc4c12c3939aebcabb9f298f8a29130bdd60e80dbf"
V16_SNAPSHOT = "c8a8456aa79023aefa9f9afeacc8dcb8ed9ec326c83fd3aa5710c439a03aa81d"
V17_ENTRY = "d03be589a881aa222869a68bd7bd87dd706c6b77947077b2b4baae42af374aaa"
ENTRY_INTERFACE = "bootstrap_scalar.main"
# Independent maintained-reader readiness receipts for the source-command rows.
FIELD_HASHES = {
    "command_main": "d9d5af64deebf542f3996cf1efe45c5a65e6a6104bf59c06f76a0d58313a719e",
    "launch": "d9d699320a695915700d190b0d24e92dd13cd83a08c9795355600a08b94e9eb4",
    "launch_projector": "25eaa344fe25e1cad25915f8d9a337874786fe59ab26741de15af6900637c475",
    "project_call": "e2d5528f6928daaacfc8cf517a1fe04f171d8cca72c5b0411e1f1605877554e7",
    "row_projector": "2b91913e34db47851572538fccee64b4467de2863d508aa329ad059ff95469b8",
}


def source_archives(run, git, checkout, stdio):
    require(not run.command("checkout-status", git, "-C", checkout, "status", "--porcelain").stdout,
            "expected a clean source checkout")
    packages = seed_suite.PACKAGES
    server = seed_suite.SEED_MANIFEST.parent
    artifacts = {
        "seed": (REVISIONS["seed"], (server, *seed_suite.SEED_SOURCES)),
        "compiler": (V17, (server, *(packages / name for name in
                                      (*seed_suite.DEPENDENCIES, KERNEL, STDIO_PACKAGE)))),
        "parent": (V16, (packages / KERNEL,)),
        "reader": (REVISIONS["reader"], (packages / READER,)),
    }
    paths, records = {}, {}
    for name, (revision, selected) in artifacts.items():
        target = run.root / f"source-{name}"
        target.mkdir()
        archive(run, git, checkout, name, revision, target, selected)
        tree = run.command(f"tree-{name}", git, "-C", checkout, "rev-parse",
                           f"{revision}^{{tree}}").stdout.decode().strip()
        paths[name] = target
        records[name] = {"revision": revision, "tree": tree,
                         "archive_sha256": digest(run.root / f"archive-{name}.stdout")}
    for name, hashes in stdio["source_files"].items():
        require(input_files(paths["compiler"] / packages / name) == hashes,
                f"{name}: host archive input differs from the public v17 source")
    for name in seed_suite.DEPENDENCIES:
        for role in ("parent", "reader"):
            shutil.copytree(paths["compiler"] / packages / name, paths[role] / packages / name)
    bundles = {}
    for role, package, snapshot in (("compiler", KERNEL, V17_SNAPSHOT), ("parent", KERNEL, V16_SNAPSHOT),
                                     ("reader", READER, SNAPSHOTS[READER])):
        target = run.root / f"{role}-bundle"
        seed_suite.write_bundle(target, paths[role], package, seed_suite.HOSTED,
                                snapshots=SNAPSHOTS | {package: snapshot})
        bundles[role] = target
    return paths, bundles, records


def binding_selection():
    return {
        "entry_point": ENTRY_INTERFACE,
        "bindings": [
            {"interface": ENTRY_INTERFACE, "implementation": V17_ENTRY, "required_contract": CONTRACT},
            {"interface": "bootstrap_scalar.run_frame", "implementation": FRAME, "required_contract": CONTRACT},
        ],
    }


def seed_sources(run, seed, bundles):
    selection = binding_selection()
    path = run.root / "bindings.json"
    path.write_text(json.dumps(selection, indent=2) + "\n", encoding="utf-8")
    source = run.root / "kernel.rs"
    args = (seed, bundles["compiler"], "--binding-selection")
    first = run.command("emit-kernel", *args, path)
    repeat = run.command("reemit-kernel", *args, path)
    require(first.stdout and first.stdout == repeat.stdout and not (first.stderr or repeat.stderr),
            "v17 seed emission did not repeat exactly")
    source.write_bytes(first.stdout)
    selection["bindings"][0]["implementation"] = FRAME
    wrong = run.root / "wrong-bindings.json"
    wrong.write_text(json.dumps(selection) + "\n", encoding="utf-8")
    require(not run.command("wrong-binding", *args, wrong, exit_status=1).stdout,
            "wrong v17 binding emitted Rust")
    bad_bundle = run.root / "wrong-dependency-bundle"
    shutil.copytree(bundles["compiler"], bad_bundle)
    index = bad_bundle / "stage0-bundle.json"
    manifest = json.loads(index.read_bytes())
    manifest["dependencies"][0]["snapshot_id"] = SNAPSHOTS["stdlib"]
    index.write_text(json.dumps(manifest) + "\n", encoding="utf-8")
    require(not run.command("wrong-bundle-dependency", seed, bad_bundle, "--binding-selection",
                            path, exit_status=1).stdout, "wrong dependency emitted Rust")
    reader = run.root / "reader.rs"
    run.emit("emit-reader", seed, bundles["reader"], reader)
    return source, reader


def link(run, rustc, linker, source, label, level, library=None):
    extern = ("--extern", f"llmlang_native={library}") if library is not None else ()
    binary = run.root / label
    run.command(f"link-{label}", rustc, "--edition=2021", "--target", TARGET, "--crate-name",
                "bootstrap_v17", "-C", "overflow-checks=yes", "-C", f"opt-level={level}",
                "-C", f"linker={linker}", *extern, source, "-o", binary)
    return binary


def authenticated_fields(run, reader, bundles):
    from bootstrap_scalar_own_validator_e2e import SIGNATURES
    from bootstrap_scalar_recursive_emitter_e2e import EMITTER, PROJECTOR, pins
    from bootstrap_scalar_recursive_launcher_e2e import COMMAND_MAIN, LAUNCH_PROJECTORS
    from bootstrap_scalar_recursive_validator_e2e import pick

    def tables(bundle):
        package = bundle / KERNEL
        functions = {row["implHash"]: row for row in json.loads((package / "functions.json").read_bytes())}
        signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                      for row in json.loads((package / "function_signatures.json").read_bytes())}
        return functions, signatures

    functions, signatures = tables(bundles["compiler"])
    identities = {name: pins(pick(functions, prefix)) for name, prefix in
                  (LAUNCH_PROJECTORS | {"field_end": PROJECTOR["field_end"],
                                        "emitter_projector": PROJECTOR["emitter_projector"],
                                        "emit": EMITTER, "launch": FRAME, "v17_main": V17_ENTRY}).items()}
    for name, text in SIGNATURES.items():
        selected, = (row for row in functions.values() if signatures[row["functionSignatureHash"]] == text)
        identities[name] = pins(selected)
    parent, _ = tables(bundles["parent"])
    identities["command_main"] = pins(parent[COMMAND_MAIN])

    fields, commands = {}, {}
    for name, identity in identities.items():
        role, snapshot = ("parent", V16_SNAPSHOT) if name == "command_main" else ("compiler", V17_SNAPSHOT)
        args = ("bundle-fields", bundles[role], snapshot, KERNEL, *identity)
        commands[name] = args
        result = run.command(f"fields-{name}", reader, *args)
        require(result.stdout and not result.stderr, f"{name}: reader export failed")
        if name in FIELD_HASHES:
            require(hashlib.sha256(result.stdout).hexdigest() == FIELD_HASHES[name],
                    f"{name}: fields differ from the independent reader check")
        path = run.root / f"{name}.fields"
        path.write_bytes(result.stdout)
        fields[name] = path
    args = list(commands["command_main"])
    args[4] = V17_ENTRY
    result = run.command("fields-wrong-command-binding", reader, *args, exit_status=1)
    require(not (result.stdout or result.stderr), "reader emitted fields for the wrong command binding")
    return identities, fields


def project(run, kernel, level, identities, fields):
    from bootstrap_scalar_recursive_launcher_e2e import LAUNCH_PROJECTORS, LINK_PREFIX, LINK_SUFFIX
    from bootstrap_scalar_recursive_validator_e2e import CLOSURE, cases

    deps = tuple(SNAPSHOTS[name] for name in ("builtin", "stdlib"))
    preliminary = {
        name: ("project-launcher-projector", *identities[name], *deps)
        for name in (*LAUNCH_PROJECTORS, "command_main")
    }
    for name in ("field_end", "emitter_projector"):
        preliminary[name] = ("project-projector", *identities[name], *deps)
    existing = cases({name: fields[name].read_bytes() for name in CLOSURE}, identities, deps)
    canonical = {name: args for name, args, _, status in existing if not status}
    launch = ("project-launch", *identities["launch"], STDIO)
    commands = preliminary | canonical | {"launch": launch}
    records, modules = {}, {}
    for name, args in commands.items():
        result = run.command(f"O{level}-{name}", kernel, *args, stdin_path=fields[name])
        require(result.stdout and not result.stderr, f"{name}: source command emitted no Rust")
        modules[name] = result.stdout
        records[name] = {"producer_sha256": digest(kernel), "fields_sha256": digest(fields[name]),
                         "rust_sha256": hashlib.sha256(result.stdout).hexdigest(), "mode": args[0]}
    wrong_dep = ("project-emitter", *identities["emit"], *reversed(deps))
    unsupported = ("project-launcher-projector", *identities["v17_main"], *deps)
    for label, args, role in (("wrong-source-dependency", wrong_dep, "emit"),
                              ("v17-entry-outside-parent-projector-profile", unsupported, "v17_main")):
        result = run.command(f"O{level}-{label}", kernel, *args, stdin_path=fields[role], exit_status=1)
        require(not (result.stdout or result.stderr), f"{label}: rejected source emitted output")
    normal = LINK_PREFIX + modules["launch"] + LINK_SUFFIX
    source = run.root / f"launcher-O{level}.rs"
    source.write_bytes(b"\n".join([*(modules[name] for name in preliminary),
                                   *(modules[name] for name in CLOSURE), normal]))
    return source, records, canonical | {"launch": launch}, modules


def build(args):
    checkout = args.checkout.resolve(strict=True)
    output = args.output.resolve()
    require(output != checkout and checkout not in output.parents, "output must be outside checkout")
    cargo_home = args.cargo_home.resolve(strict=True)
    target = args.cargo_target.resolve() if args.cargo_target else output / "target"
    require(target != checkout and checkout not in target.parents
            and target != output and (output not in target.parents or target == output / "target"),
            "Cargo target must be separate from archived inputs")
    rustc, cargo = (executable(args.toolchain_bin / name) for name in ("rustc", "cargo"))
    linker = pinned_file(executable(args.linker), args.linker_sha256)
    z3 = pinned_file(executable(args.z3), args.z3_sha256)
    git, readelf = (executable(Path(path)) for path in ("/usr/bin/git", "/usr/bin/readelf"))
    tool_hashes = {str(path): digest(path) for path in (rustc, cargo, linker, z3, git, readelf)}
    archive_path, stdio = stdio_input(args.stdio_receipt.absolute(), args.stdio_receipt_sha256, digest(rustc))
    run = Run(output, cargo_home)
    rust_version = run.command("rustc-version", rustc, "-vV").stdout.decode().splitlines()
    require({f"release: {RUST_VERSION}", f"commit-hash: {RUST_COMMIT}", f"host: {TARGET}"} <= set(rust_version),
            f"expected rustc {RUST_VERSION} for {TARGET}")
    cargo_version = run.command("cargo-version", cargo, "--version").stdout.decode().strip()
    require(cargo_version.startswith(f"cargo {RUST_VERSION} "), f"expected Cargo {RUST_VERSION}")
    require(run.command("z3-version", z3, "--version").stdout.decode().strip() == Z3_VERSION,
            f"expected {Z3_VERSION}")
    sources, bundles, revisions = source_archives(run, git, checkout, stdio)
    fingerprints = {str(path): input_files(path) for path in (*sources.values(), *bundles.values())}
    compiler = configure_compiler(run, rustc, linker, z3)
    if args.cached_seed:
        seed = output / "llmlang-stage0"
        shutil.copyfile(pinned_file(args.cached_seed.absolute(), args.cached_seed_sha256), seed)
        seed.chmod(0o700)
        pinned_file(seed, args.cached_seed_sha256)
        seed_build = {"method": "explicit-pinned-seed", "sha256": args.cached_seed_sha256}
    else:
        seed, seed_build = build_seed(run, cargo, sources["seed"] / seed_suite.SEED_MANIFEST, target, args.jobs)
    kernel_rust, reader_rust = seed_sources(run, seed, bundles)
    reader = link(run, compiler, linker, reader_rust, "reader", 0)
    tests = sources["compiler"] / seed_suite.SEED_MANIFEST.parent / "tests"
    sys.path.insert(0, str(tests))
    from bootstrap_scalar_own_launch_e2e import compare_processes, compiler_inputs

    identities, fields = authenticated_fields(run, reader, bundles)
    library = output / ARCHIVE
    shutil.copyfile(archive_path, library)
    pinned_file(library, stdio["archive"]["sha256"])
    levels = {}
    for level in (0, 3):
        kernel = link(run, compiler, linker, kernel_rust, f"kernel-O{level}", level)
        rust, components, requests, expected = project(run, kernel, level, identities, fields)
        launcher = link(run, compiler, linker, rust, f"launcher-O{level}", level, library)
        for name, argv in requests.items():
            observed = run.command(f"linked-O{level}-{name}", launcher, *argv, stdin_path=fields[name])
            require(observed.stdout == expected[name] and not observed.stderr,
                    f"linked O{level} launcher differs for {name}")
        wrong_dep = ("project-emitter", *identities["emit"], SNAPSHOTS["stdlib"], SNAPSHOTS["builtin"])
        refused = run.command(f"linked-O{level}-wrong-dependency", launcher, *wrong_dep,
                              stdin_path=fields["emit"], exit_status=1)
        require(not (refused.stdout or refused.stderr), "linked launcher accepted wrong dependencies")
        run.environment["RUSTC"] = str(compiler)
        with patch.dict(os.environ, run.environment, clear=True):
            compare_processes(output, kernel, launcher)
        levels[f"O{level}"] = {
            "kernel": elf_receipt(run, readelf, f"kernel-O{level}", kernel),
            "launcher": elf_receipt(run, readelf, f"launcher-O{level}", launcher),
            "rust_sha256": digest(rust), "compiler_owned_components": components,
            "matching_frames": len(compiler_inputs()), "matching_process_failures": 6,
            "matching_source_commands": list(requests),
        }
    require(levels["O0"]["rust_sha256"] == levels["O3"]["rust_sha256"],
            "O0 and O3 projector outputs differ")
    require(all(input_files(Path(path)) == hashes for path, hashes in fingerprints.items()),
            "archived input changed")
    require(all(digest(Path(path)) == checksum for path, checksum in tool_hashes.items()), "tool changed")
    stdio_input(args.stdio_receipt.absolute(), args.stdio_receipt_sha256, digest(rustc))
    return save_receipt(run, "v17-launcher-handoff.json", {
        "scope": "adr016-v17-public-source-command-handoff", "revisions": revisions,
        "source_files": fingerprints, "snapshot": V17_SNAPSHOT, "seed_build": seed_build,
        "stage0": elf_receipt(run, readelf, "seed", seed),
        "stage0_entry": V17_ENTRY, "projected_entry": identities["command_main"][0],
        "binding_selection_sha256": digest(output / "bindings.json"),
        "kernel_rust_sha256": digest(kernel_rust), "reader_rust_sha256": digest(reader_rust),
        "reader": elf_receipt(run, readelf, "reader", reader),
        "host_stdio": {"producer": stdio["producer"], "archive": stdio["archive"],
                       "receipt_sha256": args.stdio_receipt_sha256, "tools": stdio["tools"]},
        "tools": {"sha256": tool_hashes, "rustc_version": rust_version, "cargo_version": cargo_version},
        "levels": levels,
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "toolchain-bin", "cargo-home", "linker", "z3", "stdio-receipt"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("linker", "z3", "stdio-receipt"):
        parser.add_argument(f"--{name}-sha256", required=True)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--cargo-target", type=Path)
    group.add_argument("--cached-seed", type=Path)
    parser.add_argument("--cached-seed-sha256")
    parser.add_argument("--jobs", type=int, choices=range(1, 9), default=1)
    args = parser.parse_args()
    if bool(args.cached_seed) != bool(args.cached_seed_sha256):
        parser.error("--cached-seed and --cached-seed-sha256 must be supplied together")
    try:
        print(build(args))
    except (AssertionError, BootstrapError, KeyError, OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
