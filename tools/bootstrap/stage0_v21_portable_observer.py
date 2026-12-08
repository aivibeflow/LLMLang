"""Verify a portable roundtrip for an exact authenticated lowerer row."""

import argparse
import json
from dataclasses import dataclass
from pathlib import Path
import shutil
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap import seed_suite
from bootstrap.native_provider_proof import archive
from bootstrap.stage0_current_entry_diagnostic import (
    BODY_SIGNATURE, CONTRACT, KERNEL, PROJECT, SNAPSHOTS, SYSTEM, export_fields,
)
from bootstrap.stage0_v14_artifacts import REVISIONS, elf_receipt
from bootstrap.stage0_v14_launcher import pinned_file, receipt, save_receipt
from bootstrap.stage0_v17_launcher import link
from bootstrap.stage0_v21_lowerer_carrier import (
    FIELD_SHA256, IMPLEMENTATION, REVISION, ROW_BYTES, SNAPSHOT, TREE,
)
from bootstrap_conformance import BootstrapError, Run, digest, executable, input_files, require

@dataclass(frozen=True)
class ObserverProfile:
    commit: str
    tree: str
    snapshot: str
    implementation: str
    fields_sha256: str
    row_bytes: int

    @property
    def source_pin(self):
        return {"commit": self.commit, "tree": self.tree, "snapshot": self.snapshot}


PROFILES = {
    "v21": ObserverProfile(REVISION, TREE, SNAPSHOT, IMPLEMENTATION, FIELD_SHA256, ROW_BYTES),
    "v22": ObserverProfile(
        "fb587274bde200c462db2ff2cacdd25fd4098f7b",
        "45e67021fc940288d39cedc54ad9c3cd744fb19e",
        "a464fc9e37200ef96f923aac7ebcca3d9778d30bacacbb5e42c1401d321b37f8",
        "bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238",
        "a888813cc0dec9ab73940e1ffaa3ea9525ea73e1c52bddd1bd784b17e7adb59e",
        91675,
    ),
}
OBSERVER = Path(__file__).resolve().with_name("lowerer_row_observer.rs")


def archive_row(run, checkout, reader, profile, other_snapshot):
    git = executable(Path("/usr/bin/git"))
    require(not run.command("checkout-status", git, "-C", checkout, "status", "--porcelain").stdout,
            "expected a clean checkout")
    require(run.command("source-tree", git, "-C", checkout, "rev-parse",
                        f"{profile.commit}^{{tree}}").stdout.decode().strip() == profile.tree,
            "unexpected lowerer source tree")
    source = run.root / "source"
    source.mkdir()
    archive(run, git, checkout, "source", profile.commit, source, (*SYSTEM, seed_suite.PACKAGES / KERNEL))
    bundle = run.root / "bundle"
    seed_suite.write_bundle(bundle, source, KERNEL, seed_suite.HOSTED,
                            snapshots=SNAPSHOTS | {KERNEL: profile.snapshot})
    manifest = json.loads((source / seed_suite.PACKAGES / KERNEL / "manifest.json").read_bytes())
    # The existing argument order is builtin, then stdlib. Read their selected
    # versions and snapshot IDs from this profile's archived package metadata.
    dependencies = [
        json.loads((source / seed_suite.PACKAGES / name / "package.json").read_bytes())
        for name in ("builtin", "stdlib")
    ]
    require(manifest["dependencies"] == {
        item["name"]: item["selection"]["version"] for item in dependencies
    }, "archived lowerer dependency versions differ")
    ordered = tuple(item["snapshot_id"] for item in dependencies)
    fingerprints = {str(path): input_files(path) for path in (source, bundle)}
    row, field = export_fields(run, reader, "lowerer", bundle, profile.snapshot, profile.implementation,
                               BODY_SIGNATURE, profile.fields_sha256)
    require(row.stat().st_size == profile.row_bytes, "authenticated lowerer row size differs")
    wrong = run.command("reader-wrong-snapshot", reader, "bundle-fields", bundle, other_snapshot,
                        KERNEL, profile.implementation, CONTRACT, BODY_SIGNATURE, exit_status=1)
    require(not (wrong.stdout or wrong.stderr), "reader exported fields under the wrong snapshot")
    return row, field, ordered, fingerprints


def check_observer(run, observer, level, row, pins, other):
    data = row.read_bytes()
    flags = [
        ("wrong-snapshot", (pins[0], other.snapshot, *pins[2:])),
        ("wrong-package", (*pins[:2], "stdlib", *pins[3:])),
        ("wrong-implementation", (*pins[:3], other.implementation, *pins[4:])),
        ("wrong-contract", (*pins[:4], "0" * 64, *pins[5:])),
        ("wrong-signature", (*pins[:5], "0" * 64, *pins[6:])),
        ("wrong-dependencies", (*pins[:-2], *reversed(pins[-2:]))),
        ("unsupported-projection", (PROJECT, *pins[1:])),
    ]
    body = 8 + int.from_bytes(data[:4], "little")
    fixtures = {
        "truncated": data[:-1],
        "over-bound": data + b"\x00",
        "malformed-length": b"\xff\xff\xff\xff" + data[4:],
        "wrong-body": data[:body] + bytes([data[body] ^ 1]) + data[body + 1:],
    }
    accepted = run.command(f"roundtrip-{level}", observer, *pins, stdin_path=row)
    require(accepted.stdout == data and not accepted.stderr, f"{level}: roundtrip bytes differ")
    for label, argv in flags:
        refused = run.command(f"{label}-{level}", observer, *argv, stdin_path=row, exit_status=1)
        require(not (refused.stdout or refused.stderr), f"{level}: {label} emitted bytes")
    for label, changed in fixtures.items():
        path = run.root / f"{label}.fields"
        if level == "O0":
            path.write_bytes(changed)
        refused = run.command(f"{label}-{level}", observer, *pins, stdin_path=path, exit_status=1)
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
    profile = PROFILES[args.profile]
    other = PROFILES["v22" if args.profile == "v21" else "v21"]
    row, field, ordered, fingerprints = archive_row(run, checkout, reader, profile, other.snapshot)
    invocation = ("observe-fields", profile.snapshot, KERNEL, profile.implementation,
                  CONTRACT, BODY_SIGNATURE, *ordered)
    source_hash = digest(OBSERVER)
    source = output / OBSERVER.name
    shutil.copyfile(OBSERVER, source)
    pins = output / "observer-pins.rs"
    pins.write_text(f"const ROW_BYTES: usize = {profile.row_bytes};\n"
                    f"const PINS: [&str; {len(invocation)}] = [\n"
                    + "".join(f"    {json.dumps(value)},\n" for value in invocation) + "];\n", encoding="utf-8")
    pins_hash = digest(pins)
    readelf = executable(Path("/usr/bin/readelf"))
    levels = {}
    for level in ("O0", "O3"):
        label = f"{args.profile}-observer-{level}"
        binary = link(run, rustc, linker, source, label, int(level[1:]))
        refusals = check_observer(run, binary, level, row, invocation, other)
        levels[level] = {"artifact": elf_receipt(run, readelf, label, binary),
                         "output_sha256": digest(output / f"roundtrip-{level}.stdout"),
                         "refused": refusals}
    require(all(input_files(Path(path)) == hashes for path, hashes in fingerprints.items()),
            "archived source or bundle changed")
    pinned_file(row, profile.fields_sha256)
    pinned_file(source, source_hash)
    pinned_file(pins, pins_hash)
    pinned_file(OBSERVER, source_hash)
    pinned_file(upstream_path, args.tool_receipt_sha256)
    pinned_file(reader, upstream["reader"]["sha256"])
    for path, checksum in tools.items():
        pinned_file(Path(path), checksum)
    return save_receipt(run, f"{args.profile}-portable-observer.json", {
        "scope": f"adr016-{args.profile}-authenticated-field-row-roundtrip",
        "source": profile.source_pin, "source_archive_sha256": digest(output / "archive-source.stdout"),
        "tool_receipt_sha256": args.tool_receipt_sha256, "reader": upstream["reader"],
        "tools": tools, "row": field | {"bytes": profile.row_bytes}, "maximum_bytes": profile.row_bytes,
        "overflow_probe_bytes": profile.row_bytes + 1, "invocation": list(invocation),
        "ordered_dependency_snapshots": list(ordered),
        "observer_rust_sha256": source_hash, "generated_pins_sha256": pins_hash, "levels": levels,
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "tool-receipt", "rustc", "linker"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--tool-receipt-sha256", required=True)
    parser.add_argument("--profile", choices=PROFILES, default="v21")
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, KeyError, OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
