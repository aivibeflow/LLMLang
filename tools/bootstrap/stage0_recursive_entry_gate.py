"""Check published recursive entry and link the exact authenticated v17 entry target."""

import argparse
import hashlib
import json
import os
import shutil
from pathlib import Path
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap import seed_suite
from bootstrap.native_provider_proof import archive
from bootstrap.stage0_v14_artifacts import CONTRACT, FRAME, KERNEL, READER, REVISIONS, SNAPSHOTS, elf_receipt
from bootstrap.stage0_v14_launcher import (
    ARCHIVE, STDIO_PACKAGE, pinned_file, receipt, save_receipt, stdio_input,
)
from bootstrap.stage0_v17_entry_target import verify_own_target
from bootstrap.stage0_v17_launcher import (
    ENTRY_INTERFACE, FIELD_HASHES, V16, V16_SNAPSHOT, V17, V17_ENTRY, V17_SNAPSHOT, link,
)
from bootstrap_conformance import (
    BootstrapError, RUST_COMMIT, RUST_VERSION, TARGET, Z3_VERSION, Run, digest, executable,
    input_files, require,
)

V18 = "57235debb158ea330da22c98fd000dab9c65963a"
V18_SNAPSHOT = "905cb366e50d90a924133b7a9da0a4282150ba2082ef124b0a5b1dd29eacba93"
V18_ENTRY = "c812750ee247cd3ed79af3f5acdff6216bfed686aff15e9242842e2e3d79690f"
V16_ENTRY = "b1deebc6be8ed05309aa9b255bc7189d03c77e638605d46f1c622f37aa29db37"
ENTRY_SIGNATURE = "db81768e3d6e813f315bc28fb67fa8909a31cbbfdd7f181ddf5d7b968f63159d"
V17_FIELDS = "65fff0cbc7da074a0bd5bea6958f73131f513aa79318bd1a761105b8a7498128"
ENTRIES = {
    "v16-control": (V16, V16_SNAPSHOT, V16_ENTRY, FIELD_HASHES["command_main"]),
    "v17": (V17, V17_SNAPSHOT, V17_ENTRY, V17_FIELDS),
    "v18": (V18, V18_SNAPSHOT, V18_ENTRY, None),
}
MODULES = {
    "project_command_entry": (
        "b32a954dddf3e7507834a758bf2ed793826dd32a7b672e95cca3cb72264270f9",
        "c6e8084a63736d84ef835807d674ef4efa90233aeec767b0a4e60f203b16f88a",
        "project-launcher-projector",
    ),
    "lower_command_entry": (
        "6adb70e31cea06ccffe31edc09b6266f8b80393a8d2f93345dadac4d8a4d2e3c",
        "c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2",
        "project-launcher-projector",
    ),
    "field_end": (
        "d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc",
        "6121931ff48bc84a61d2112fc1c9f15a84833e5cdd1c0beba44aa5454b336585",
        "project-projector",
    ),
}
SYSTEM = tuple(seed_suite.PACKAGES / name for name in seed_suite.DEPENDENCIES)
DEPENDENCIES = tuple(SNAPSHOTS[name] for name in ("builtin", "stdlib"))


def archive_bundles(run, git, checkout):
    require(not run.command("checkout-status", git, "-C", checkout, "status", "--porcelain").stdout,
            "expected a clean checkout")
    result, revisions, files = {}, {}, {}
    inputs = {name: (rev, KERNEL, snapshot) for name, (rev, snapshot, _, _) in ENTRIES.items()}
    inputs["reader"] = (REVISIONS["reader"], READER, SNAPSHOTS[READER])
    for name, (rev, package, snapshot) in inputs.items():
        source = run.root / f"source-{name}"
        source.mkdir()
        paths = (*SYSTEM, seed_suite.PACKAGES / package)
        if name == "v17":
            paths += (seed_suite.PACKAGES / STDIO_PACKAGE,)
        if name == "v18":
            paths += (seed_suite.SEED_MANIFEST.parent,)
        archive(run, git, checkout, name, rev, source, paths)
        revisions[name] = {
            "commit": rev,
            "tree": run.command(f"tree-{name}", git, "-C", checkout, "rev-parse",
                                f"{rev}^{{tree}}").stdout.decode().strip(),
            "archive_sha256": digest(run.root / f"archive-{name}.stdout"),
        }
        bundle = run.root / f"{name}-bundle"
        seed_suite.write_bundle(bundle, source, package, seed_suite.HOSTED, snapshots=SNAPSHOTS | {package: snapshot})
        files.update({str(path): input_files(path) for path in (source, bundle)})
        result[name] = bundle
    return result, revisions, files


def export_fields(run, reader, label, bundle, snapshot, implementation, signature, expected=None):
    argv = ("bundle-fields", bundle, snapshot, KERNEL, implementation, CONTRACT, signature)
    result = run.command(f"fields-{label}", reader, *argv)
    require(result.stdout and not result.stderr, f"{label}: expected authenticated bytes")
    path = run.root / f"{label}.fields"
    path.write_bytes(result.stdout)
    checksum = digest(path)
    require(expected is None or checksum == expected, f"{label}: authenticated fields differ from pin")
    return path, {"snapshot": snapshot, "implementation": implementation, "contract": CONTRACT,
                  "signature": signature, "fields_sha256": checksum}


def stage0_target(run, seed, bundle, label, implementation):
    document = {
        "entry_point": ENTRY_INTERFACE,
        "bindings": [
            {"interface": ENTRY_INTERFACE, "implementation": implementation, "required_contract": CONTRACT},
            {"interface": "bootstrap_scalar.run_frame", "implementation": FRAME, "required_contract": CONTRACT},
        ],
    }
    selection = run.root / f"{label}-bindings.json"
    selection.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")
    emitted = run.command(f"stage0-{label}", seed, bundle, "--binding-selection", selection)
    require(emitted.stdout and not emitted.stderr, f"{label}: Stage 0 emitted no Rust")
    rust = run.root / f"{label}.rs"
    rust.write_bytes(emitted.stdout)
    return rust, selection


def probe(run, label, launcher, entries):
    for role, (_, _, implementation, _) in ENTRIES.items():
        status = int(role != "v16-control")
        argv = ("project-launcher-projector", implementation, CONTRACT, ENTRY_SIGNATURE, *DEPENDENCIES)
        result = run.command(f"{label}-{role}", launcher, *argv, stdin_path=entries[role], exit_status=status)
        require(not result.stderr and bool(result.stdout) == (status == 0),
                f"{label}: unexpected {role} projection result")
        if not status:
            control = result.stdout
    for suffix, input_role, deps in (
        ("wrong-binding", "v17", DEPENDENCIES),
        ("wrong-dependency", "v16-control", tuple(reversed(DEPENDENCIES))),
    ):
        result = run.command(f"{label}-{suffix}", launcher, "project-launcher-projector",
                             V16_ENTRY, CONTRACT, ENTRY_SIGNATURE, *deps,
                             stdin_path=entries[input_role], exit_status=1)
        require(not (result.stdout or result.stderr), f"{label}: wrong pin emitted output")
    return control


def build(args):
    checkout, output = args.checkout.resolve(strict=True), args.output.resolve()
    require(output != checkout and checkout not in output.parents, "output must be outside checkout")
    rustc, z3, linker = map(executable, (args.rustc, args.z3, args.linker))
    pinned_file(rustc, args.rustc_sha256)
    pinned_file(z3, args.z3_sha256)
    pinned_file(linker, args.linker_sha256)
    upstream = receipt(args.seed_receipt.absolute(), args.seed_receipt_sha256, "adr016-stage0-v14-projector-inputs")
    require(upstream["revisions"]["seed"]["revision"] == REVISIONS["seed"]
            and upstream["seed_build"] == {"method": "cargo", "cargo_executable_fresh": False}
            and args.rustc_sha256 in upstream["host_tools"]["sha256"].values(),
            "expected the matching archived Cargo seed receipt")
    seed = pinned_file(args.seed_receipt.absolute().parent / "llmlang-stage0", upstream["elf"]["seed"]["sha256"])
    executable(seed)
    git, readelf = (executable(Path(path)) for path in ("/usr/bin/git", "/usr/bin/readelf"))
    tool_hashes = {str(path): digest(path) for path in (rustc, z3, linker, git, readelf, seed)}
    run = Run(output, output)
    run.environment.update(Z3=str(z3), RUSTC=str(rustc))
    rust_version = run.command("rustc-version", rustc, "-vV").stdout.decode().splitlines()
    require({f"release: {RUST_VERSION}", f"commit-hash: {RUST_COMMIT}", f"host: {TARGET}"} <= set(rust_version),
            f"expected rustc {RUST_VERSION} for {TARGET}")
    require(run.command("z3-version", z3, "--version").stdout.decode().strip() == Z3_VERSION,
            f"expected {Z3_VERSION}")
    bundles, revisions, inputs = archive_bundles(run, git, checkout)
    stdio_path, stdio = stdio_input(args.stdio_receipt.absolute(), args.stdio_receipt_sha256, args.rustc_sha256)
    for name, files in stdio["source_files"].items():
        require(input_files(output / "source-v17" / seed_suite.PACKAGES / name) == files,
                f"{name}: host archive input differs from the public v17 source")
    library = output / ARCHIVE
    shutil.copyfile(stdio_path, library)
    pinned_file(library, stdio["archive"]["sha256"])
    reader_source = output / "reader.rs"
    run.emit("stage0-reader", seed, bundles["reader"], reader_source)
    reader = link(run, rustc, linker, reader_source, "reader", 0)
    entries, pins = {}, {}
    for name, (_, snapshot, implementation, expected) in ENTRIES.items():
        entries[name], pins[name] = export_fields(run, reader, name, bundles[name], snapshot,
                                                  implementation, ENTRY_SIGNATURE, expected)
    modules = {name: export_fields(run, reader, name, bundles["v18"], V18_SNAPSHOT, implementation, signature)
               for name, (implementation, signature, _) in MODULES.items()}
    v17, own_selection = stage0_target(run, seed, bundles["v17"], "v17-native", pins["v17"]["implementation"])
    replay = run.command("stage0-v17-native-replay", seed, bundles["v17"], "--binding-selection", own_selection)
    require(replay.stdout == v17.read_bytes() and not replay.stderr, "v17 target emission differs on replay")
    v18, _ = stage0_target(run, seed, bundles["v18"], "v18-native", pins["v18"]["implementation"])

    sys.path.insert(0, str(output / "source-v18" / seed_suite.SEED_MANIFEST.parent / "tests"))
    from bootstrap_scalar_own_launch_e2e import compare_processes, compiler_inputs
    from bootstrap_scalar_recursive_entry_e2e import TRANSPORT

    (output / "transport.rs").write_bytes(TRANSPORT)
    levels = {}
    for level in (0, 3):
        vk = link(run, rustc, linker, v17, f"v17-O{level}", level)
        native = link(run, rustc, linker, v18, f"v18-O{level}", level)
        native_control = probe(run, f"native-O{level}", native, entries)
        fragments, carried = {}, {}
        producer_hash = digest(native)
        for name, (source_path, pin) in modules.items():
            projected = run.command(f"carry-{name}-O{level}", native, MODULES[name][2],
                                    pin["implementation"], pin["contract"], pin["signature"], *DEPENDENCIES,
                                    stdin_path=source_path)
            require(projected.stdout and not projected.stderr, f"{name}: native projector emitted no Rust")
            fragment = output / f"{name}-O{level}.rs"
            fragment.write_bytes(projected.stdout)
            fragments[name] = projected.stdout
            carried[name] = pin | {"origin": "stage0-built-v18", "producer_elf_sha256": producer_hash,
                                   "rust_sha256": digest(fragment)}
        combined = output / f"entry-producer-O{level}.rs"
        combined.write_bytes(b"\n".join([*fragments.values(), TRANSPORT]))
        producer = link(run, rustc, linker, combined, f"entry-producer-O{level}", level)
        control = probe(run, f"projected-O{level}", producer, entries)
        require(control == native_control, "linked entry producer differs from its native positive control")
        with patch.dict(os.environ, run.environment, clear=True):
            compare_processes(output, vk, native)
        target = verify_own_target(run, rustc, linker, readelf, level, fragments, V16_ENTRY, V17_ENTRY,
                                   entries, ENTRY_SIGNATURE, DEPENDENCIES, TRANSPORT, v17, vk, library)
        levels[f"O{level}"] = {
            "own_entry_target": target,
            "v17_native_target": elf_receipt(run, readelf, f"v17-O{level}", vk),
            "v18_native_target": elf_receipt(run, readelf, f"v18-O{level}", native),
            "projected_entry_producer": elf_receipt(run, readelf, f"entry-producer-O{level}", producer),
            "projected_entry_producer_rust_sha256": digest(combined),
            "seed_carried_modules": carried,
            "v16_positive_control_rust_sha256": hashlib.sha256(control).hexdigest(),
            "matching_native_frames": len(compiler_inputs()), "matching_native_process_failures": 6,
        }
    a, b = levels.values()
    require(a["projected_entry_producer_rust_sha256"] == b["projected_entry_producer_rust_sha256"]
            and a["v16_positive_control_rust_sha256"] == b["v16_positive_control_rust_sha256"],
            "O0 and O3 emitted different Rust")
    require(a["own_entry_target"]["projected_entry_sha256"] == b["own_entry_target"]["projected_entry_sha256"]
            and a["own_entry_target"]["source_sha256"] == b["own_entry_target"]["source_sha256"],
            "O0 and O3 own-entry target Rust differs")
    stdio_input(args.stdio_receipt.absolute(), args.stdio_receipt_sha256, args.rustc_sha256)
    pinned_file(library, stdio["archive"]["sha256"])
    require(all(input_files(Path(path)) == hashes for path, hashes in inputs.items()), "archived input changed")
    require(all(digest(Path(path)) == checksum for path, checksum in tool_hashes.items()), "host tool changed")
    pinned_file(args.seed_receipt.absolute(), args.seed_receipt_sha256)
    return save_receipt(run, "recursive-entry-gate.json", {
        "scope": "adr016-authenticated-recursive-entry-profile-boundary",
        "revisions": revisions, "archived_files": inputs, "entry_fields": pins,
        "stage0": {"origin": "revalidated-archived-cargo-toolchain",
                   "revision": REVISIONS["seed"], "receipt_sha256": args.seed_receipt_sha256, "sha256": digest(seed)},
        "tools": {"sha256": tool_hashes, "rustc_version": rust_version, "z3_version": Z3_VERSION},
        "v17_handoff": {"backend": "rust-stage0-native", "rust_sha256": digest(v17),
                        "binding_selection_sha256": digest(own_selection), "field_sha256": pins["v17"]["fields_sha256"]},
        "v18_native_rust_sha256": digest(v18), "reader_rust_sha256": digest(reader_source),
        "host_transport_sha256": digest(output / "transport.rs"),
        "entry_profile": {"published_control": V16_ENTRY, "published_refused": [V17_ENTRY, V18_ENTRY],
                          "extended_target": V17_ENTRY},
        "host_stdio": {"producer": stdio["producer"], "archive": stdio["archive"],
                       "receipt_sha256": args.stdio_receipt_sha256, "tools": stdio["tools"]},
        "levels": levels,
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "rustc", "linker", "z3", "seed-receipt", "stdio-receipt"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("rustc", "linker", "z3", "seed-receipt", "stdio-receipt"):
        parser.add_argument(f"--{name}-sha256", required=True)
    try:
        print(build(parser.parse_args()))
    except (AssertionError, BootstrapError, KeyError, OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
