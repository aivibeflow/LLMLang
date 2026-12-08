"""Distinguish v19 source authentication, transport limits, and target admission."""

import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap import seed_suite
from bootstrap.native_provider_proof import archive
from bootstrap.stage0_recursive_entry_gate import (
    CONTRACT, DEPENDENCIES, ENTRIES, ENTRY_SIGNATURE, KERNEL, SNAPSHOTS, SYSTEM,
    export_fields, stage0_target,
)
from bootstrap.stage0_v14_artifacts import REVISIONS, elf_receipt
from bootstrap.stage0_v14_launcher import pinned_file, receipt, save_receipt
from bootstrap.stage0_v17_launcher import link
from bootstrap_conformance import BootstrapError, Run, digest, executable, input_files, require

V19 = "59732e043ee8d20d2024aad8f5274ace8863fa15"
V19_TREE = "4d07959ed478afec1c02c8f700e27b4964164a09"
V19_SNAPSHOT = "ce0d0c0b10c25024a6aa918986f54020d49b12c745beb1ea5464ea5382ab7f8c"
V19_ENTRY = "2d73315b874ab8a06c888853065f1054c04448fb3ac8f26f7a5a3ea1511581d3"
V19_ENTRY_FIELDS = "b7bcf6cbb17af010e3275831177934ae1f552132e6615609f22cb066f115f330"
PROJECT = "project-launcher-projector"
PORTABLE_MAX = 16384
NATIVE_MAX = 32768
BODY_SIGNATURE = "c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2"
ROUTE_SIGNATURE = "c6e8084a63736d84ef835807d674ef4efa90233aeec767b0a4e60f203b16f88a"

# Field hashes from the independent v19 source/producer checks.
MODULES = {
    "project_command_entry": (
        "fe274d57a7a24780ccb5dd449813110ae9446ecd40ff1744888a03f301d2cbae", ROUTE_SIGNATURE,
        "681c39d89694bb1f73c59170d2b3e12a721025e0a6865e60130c82d787fef172",
    ),
    "lower_command_entry": (
        "7b2f154c6372bfa61215f939c35a049f32ec9dae42a9ca92f96f30099e799b09", BODY_SIGNATURE,
        "c688c90441e90d39472d889a0c52ac67b9d766f0d5d7c0be1d0a65cb3282617f",
    ),
    "field_end": (
        "d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc",
        "6121931ff48bc84a61d2112fc1c9f15a84833e5cdd1c0beba44aa5454b336585",
        "5987edafe42b1a0dce0c024c823f0976561c4068546bf57482aaa149e0f233f5",
    ),
}
ROUTES = {
    "launcher-selector": (
        "8e954731db6c1a43187f76cf00a763f609e489e15dd41b2d1c2d776e8e0a7660",
        "c09078172543df0d95aa31f10877c1047b1ad759fd4c5619368887624a940fb3",
        "d460e9902bc708beedda97eb48f508cbbc4578f683c673cf6cf7249d0aa2f880",
    ),
    "recursive-emitter-route": (
        "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0", ROUTE_SIGNATURE,
        "c9d528167ac28306768b552a56b99b3e25986097e6e77d325b2c4b11c2c4ec8b",
    ),
}
PORTABLE_LEAF = (
    "abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338", BODY_SIGNATURE,
    "3fce029134da535dd036dece17151e2b0237bd73edee487c3ced2f80a0a7e384",
)


def archive_inputs(run, checkout, git, selected):
    bundles, sources, revisions, fingerprints = {}, {}, {}, {}
    for label, (revision, snapshot, _, _) in selected.items():
        source = run.root / f"source-{label}"
        source.mkdir()
        paths = (*SYSTEM, seed_suite.PACKAGES / KERNEL)
        if label == "v19":
            paths += (seed_suite.SEED_MANIFEST.parent,)
        archive(run, git, checkout, label, revision, source, paths)
        tree = run.command(f"tree-{label}", git, "-C", checkout, "rev-parse",
                           f"{revision}^{{tree}}").stdout.decode().strip()
        if label == "v19":
            require(tree == V19_TREE, "unexpected public v19 source tree")
        bundle = run.root / f"{label}-bundle"
        seed_suite.write_bundle(bundle, source, KERNEL, seed_suite.HOSTED, snapshots=SNAPSHOTS | {KERNEL: snapshot})
        bundles[label], sources[label] = bundle, source
        revisions[label] = {"commit": revision, "tree": tree, "snapshot": snapshot,
                            "archive_sha256": digest(run.root / f"archive-{label}.stdout")}
        fingerprints.update({str(path): input_files(path) for path in (source, bundle)})
    return bundles, sources, revisions, fingerprints


def projection(run, label, compiler, fields, pins, status):
    result = run.command(label, compiler, PROJECT, pins["implementation"], pins["contract"],
                         pins["signature"], *DEPENDENCIES, stdin_path=fields, exit_status=status)
    require(not result.stderr and bool(result.stdout) == (status == 0), f"{label}: unexpected projection output")
    return result.stdout


def build(args):
    checkout, output = args.checkout.resolve(strict=True), args.output.resolve()
    require(output != checkout and checkout not in output.parents, "output must be outside checkout")
    upstream_path = args.tool_receipt.absolute()
    upstream = receipt(upstream_path, args.tool_receipt_sha256, "adr016-v17-public-source-command-handoff")
    require(upstream["revisions"]["seed"]["revision"] == REVISIONS["seed"]
            and upstream["revisions"]["reader"]["revision"] == REVISIONS["reader"], "unexpected tool source pins")
    seed = pinned_file(upstream_path.with_name("llmlang-stage0"), upstream["stage0"]["sha256"])
    reader = pinned_file(upstream_path.with_name("reader"), upstream["reader"]["sha256"])
    rustc, linker, z3 = map(executable, (args.rustc, args.linker, args.z3))
    for tool in (rustc, linker, z3):
        require(digest(tool) == upstream["tools"]["sha256"][str(tool)], f"{tool.name}: tool differs from receipt")
    git, readelf = (executable(Path(path)) for path in ("/usr/bin/git", "/usr/bin/readelf"))
    run = Run(output, output)
    run.environment["Z3"] = str(z3)
    require(not run.command("checkout-status", git, "-C", checkout, "status", "--porcelain").stdout,
            "expected a clean checkout")
    entries = {name: ENTRIES[name] for name in ("v16-control", "v18")}
    entries["v19"] = (V19, V19_SNAPSHOT, V19_ENTRY, V19_ENTRY_FIELDS)
    bundles, sources, revisions, fingerprints = archive_inputs(run, checkout, git, entries)
    rows = {name: export_fields(run, reader, name, bundles[name], snapshot, impl, ENTRY_SIGNATURE, checksum)
            for name, (_, snapshot, impl, checksum) in entries.items()}
    for name, (impl, signature, checksum) in (MODULES | ROUTES | {"emitter_projector": PORTABLE_LEAF}).items():
        rows[name] = export_fields(run, reader, name, bundles["v19"], V19_SNAPSHOT, impl, signature, checksum)
    wrong = run.command("reader-wrong-snapshot", reader, "bundle-fields", bundles["v19"], ENTRIES["v18"][1],
                        KERNEL, V19_ENTRY, CONTRACT, ENTRY_SIGNATURE, exit_status=1)
    require(not (wrong.stdout or wrong.stderr), "reader emitted a row for the wrong snapshot")
    for name in ("v18", "v19", *ROUTES):
        require(rows[name][0].stat().st_size <= PORTABLE_MAX, f"{name}: unexpected transport overflow")
    require(PORTABLE_MAX < rows["lower_command_entry"][0].stat().st_size <= NATIVE_MAX,
            "v19 lowerer no longer demonstrates the published transport boundary")

    sys.path.insert(0, str(sources["v19"] / seed_suite.SEED_MANIFEST.parent / "tests"))
    from bootstrap_scalar_recursive_entry_e2e import TRANSPORT

    require(b".take(16385)" in TRANSPORT, "published portable transport cap changed")
    native_source, _ = stage0_target(run, seed, bundles["v19"], "v19-native", V19_ENTRY)
    results, fingerprints_by_level = {}, {}
    for level in (0, 3):
        native = link(run, rustc, linker, native_source, f"v19-native-O{level}", level)
        native_elf = elf_receipt(run, readelf, f"v19-native-O{level}", native)
        components = {}
        for name in MODULES:
            generated = projection(run, f"carry-{name}-O{level}", native, *rows[name], 0)
            path = output / f"{name}-O{level}.rs"
            path.write_bytes(generated)
            components[name] = rows[name][1] | {"rust_sha256": digest(path), "producer_elf_sha256": native_elf["sha256"]}
        producer_rust = output / f"producer-O{level}.rs"
        producer_rust.write_bytes(b"\n".join([*(output.joinpath(f"{name}-O{level}.rs").read_bytes()
                                                  for name in MODULES), TRANSPORT]))
        portable = link(run, rustc, linker, producer_rust, f"producer-O{level}", level)
        for name in ("v16-control", "field_end", "emitter_projector"):
            native_bytes = projection(run, f"native-{name}-O{level}", native, *rows[name], 0)
            portable_bytes = projection(run, f"portable-{name}-O{level}", portable, *rows[name], 0)
            require(native_bytes == portable_bytes, f"{name}: portable and native output differ")
        for name in ("v18", "v19", *ROUTES):
            projection(run, f"native-refused-{name}-O{level}", native, *rows[name], 1)
            projection(run, f"portable-refused-{name}-O{level}", portable, *rows[name], 1)
        projection(run, f"portable-over-limit-lower-O{level}", portable, *rows["lower_command_entry"], 1)
        results[f"O{level}"] = {
            "native": native_elf, "portable": elf_receipt(run, readelf, f"producer-O{level}", portable),
            "seed_carried_components": components, "portable_rust_sha256": digest(producer_rust),
        }
        fingerprints_by_level[level] = [(c["name"].removesuffix(f"-O{level}"), c["exit"], c["stdout_sha256"])
                                        for c in run.commands if c["name"].endswith(f"-O{level}")
                                        and c["name"].startswith(("carry-", "native-", "portable-"))]
    require(fingerprints_by_level[0] == fingerprints_by_level[3], "O0/O3 projection results differ")
    require(all(input_files(Path(path)) == pins for path, pins in fingerprints.items()), "archived inputs changed")
    pinned_file(upstream_path, args.tool_receipt_sha256)
    pinned_file(seed, upstream["stage0"]["sha256"])
    pinned_file(reader, upstream["reader"]["sha256"])
    return save_receipt(run, "current-entry-diagnostic.json", {
        "scope": "adr016-v19-authenticated-entry-admission-diagnostic",
        "sources": revisions, "tool_receipt_sha256": args.tool_receipt_sha256,
        "stage0": upstream["stage0"], "reader": upstream["reader"], "tools": upstream["tools"],
        "authenticated_fields": {name: pins | {"bytes": path.stat().st_size} for name, (path, pins) in rows.items()},
        "transport": {"portable_max": PORTABLE_MAX, "v19_native_max": NATIVE_MAX},
        "native_rust_sha256": digest(native_source), "levels": results,
        "matching_optimization_requests": len(fingerprints_by_level[0]),
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "tool-receipt", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--tool-receipt-sha256", required=True)
    try:
        print(build(parser.parse_args()))
    except (BootstrapError, KeyError, OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
