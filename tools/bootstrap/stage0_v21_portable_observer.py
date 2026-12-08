"""Verify an exact authenticated v21 field-row roundtrip through a portable observer."""

import argparse
import json
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap import seed_suite
from bootstrap.native_provider_proof import archive
from bootstrap.stage0_current_entry_diagnostic import (
    BODY_SIGNATURE, CONTRACT, DEPENDENCIES, KERNEL, PROJECT, SNAPSHOTS, SYSTEM,
    V19_SNAPSHOT, export_fields,
)
from bootstrap.stage0_v14_artifacts import REVISIONS, elf_receipt
from bootstrap.stage0_v14_launcher import pinned_file, receipt, save_receipt
from bootstrap.stage0_v17_launcher import link
from bootstrap.stage0_v21_lowerer_carrier import (
    FIELD_SHA256, IMPLEMENTATION, REVISION, ROW_BYTES, SNAPSHOT, SOURCE_PIN, TREE, read_row,
)
from bootstrap_conformance import BootstrapError, Run, digest, executable, input_files, require

PINS = ("observe-fields", SNAPSHOT, KERNEL, IMPLEMENTATION, CONTRACT, BODY_SIGNATURE, *DEPENDENCIES)
OBSERVER = Path(__file__).resolve().with_name("v21_lowerer_observer.rs")


def archive_row(run, checkout, reader):
    git = executable(Path("/usr/bin/git"))
    require(not run.command("checkout-status", git, "-C", checkout, "status", "--porcelain").stdout,
            "expected a clean checkout")
    require(run.command("v21-tree", git, "-C", checkout, "rev-parse",
                        f"{REVISION}^{{tree}}").stdout.decode().strip() == TREE, "unexpected v21 source tree")
    source = run.root / "source-v21"
    source.mkdir()
    archive(run, git, checkout, "v21", REVISION, source, (*SYSTEM, seed_suite.PACKAGES / KERNEL))
    bundle = run.root / "v21-bundle"
    seed_suite.write_bundle(bundle, source, KERNEL, seed_suite.HOSTED, snapshots=SNAPSHOTS | {KERNEL: SNAPSHOT})
    fingerprints = {str(path): input_files(path) for path in (source, bundle)}
    row, field = export_fields(run, reader, "lowerer", bundle, SNAPSHOT, IMPLEMENTATION, BODY_SIGNATURE, FIELD_SHA256)
    with row.open("rb") as stream:
        read_row(stream)
    wrong = run.command("reader-wrong-snapshot", reader, "bundle-fields", bundle, V19_SNAPSHOT,
                        KERNEL, IMPLEMENTATION, CONTRACT, BODY_SIGNATURE, exit_status=1)
    require(not (wrong.stdout or wrong.stderr), "reader exported fields under the wrong snapshot")
    return row, field, fingerprints


def check_observer(run, observer, level, row):
    data = row.read_bytes()
    flags = [
        ("wrong-snapshot", (PINS[0], V19_SNAPSHOT, *PINS[2:])),
        ("wrong-implementation", (*PINS[:3], "0" * 64, *PINS[4:])),
        ("wrong-dependencies", (*PINS[:-2], *reversed(DEPENDENCIES))),
        ("unsupported-projection", (PROJECT, *PINS[1:])),
    ]
    body = 8 + int.from_bytes(data[:4], "little")
    fixtures = {
        "truncated": data[:-1],
        "over-bound": data + b"\x00",
        "malformed-length": b"\xff\xff\xff\xff" + data[4:],
        "wrong-body": data[:body] + bytes([data[body] ^ 1]) + data[body + 1:],
    }
    accepted = run.command(f"roundtrip-{level}", observer, *PINS, stdin_path=row)
    require(accepted.stdout == data and not accepted.stderr, f"{level}: roundtrip bytes differ")
    for label, argv in flags:
        refused = run.command(f"{label}-{level}", observer, *argv, stdin_path=row, exit_status=1)
        require(not (refused.stdout or refused.stderr), f"{level}: {label} emitted bytes")
    for label, changed in fixtures.items():
        path = run.root / f"{label}.fields"
        if level == "O0":
            path.write_bytes(changed)
        refused = run.command(f"{label}-{level}", observer, *PINS, stdin_path=path, exit_status=1)
        require(not (refused.stdout or refused.stderr), f"{level}: {label} emitted bytes")
    return [label for label, _ in flags] + list(fixtures)


def verify(args):
    output, checkout = args.output.resolve(), args.checkout.resolve(strict=True)
    require(output != checkout and checkout not in output.parents, "output must be outside checkout")
    require(OBSERVER.is_relative_to(checkout), "observer source must come from the pinned checkout")
    upstream_path = args.tool_receipt.absolute()
    upstream = receipt(upstream_path, args.tool_receipt_sha256, "adr016-v17-public-source-command-handoff")
    require(upstream["revisions"]["reader"]["revision"] == REVISIONS["reader"], "unexpected reader source pin")
    reader = pinned_file(upstream_path.with_name("reader"), upstream["reader"]["sha256"])
    rustc, linker = map(executable, (args.rustc, args.linker))
    tools = {str(path): upstream["tools"]["sha256"][str(path)] for path in (rustc, linker)}
    for path, checksum in tools.items():
        pinned_file(Path(path), checksum)
    run = Run(output, output)
    row, field, fingerprints = archive_row(run, checkout, reader)
    source_hash = digest(OBSERVER)
    source = output / OBSERVER.name
    shutil.copyfile(OBSERVER, source)
    pins = output / "observer-pins.rs"
    pins.write_text("const PINS: [&str; " + str(len(PINS)) + "] = [\n"
                    + "".join(f"    {json.dumps(value)},\n" for value in PINS) + "];\n", encoding="utf-8")
    pins_hash = digest(pins)
    readelf = executable(Path("/usr/bin/readelf"))
    levels = {}
    for level in ("O0", "O3"):
        label = f"v21-observer-{level}"
        binary = link(run, rustc, linker, source, label, int(level[1:]))
        refusals = check_observer(run, binary, level, row)
        levels[level] = {"artifact": elf_receipt(run, readelf, label, binary),
                         "output_sha256": digest(output / f"roundtrip-{level}.stdout"),
                         "refused": refusals}
    require(input_files(output / "source-v21") == fingerprints[str(output / "source-v21")]
            and input_files(output / "v21-bundle") == fingerprints[str(output / "v21-bundle")],
            "archived source or bundle changed")
    pinned_file(row, FIELD_SHA256)
    pinned_file(source, source_hash)
    pinned_file(pins, pins_hash)
    pinned_file(OBSERVER, source_hash)
    pinned_file(upstream_path, args.tool_receipt_sha256)
    pinned_file(reader, upstream["reader"]["sha256"])
    for path, checksum in tools.items():
        pinned_file(Path(path), checksum)
    return save_receipt(run, "v21-portable-observer.json", {
        "scope": "adr016-v21-authenticated-field-row-roundtrip",
        "source": SOURCE_PIN, "source_archive_sha256": digest(output / "archive-v21.stdout"),
        "tool_receipt_sha256": args.tool_receipt_sha256, "reader": upstream["reader"],
        "tools": tools, "row": field | {"bytes": ROW_BYTES}, "maximum_bytes": ROW_BYTES,
        "overflow_probe_bytes": ROW_BYTES + 1, "invocation": list(PINS),
        "observer_rust_sha256": source_hash, "generated_pins_sha256": pins_hash, "levels": levels,
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "tool-receipt", "rustc", "linker"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--tool-receipt-sha256", required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, KeyError, OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
