"""Carry one authenticated v21 lowerer row to the existing native target."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap import seed_suite
from bootstrap.native_provider_proof import archive
from bootstrap.stage0_current_entry_diagnostic import (
    BODY_SIGNATURE, CONTRACT, DEPENDENCIES, KERNEL, PROJECT, SNAPSHOTS, SYSTEM,
    V19_SNAPSHOT, export_fields, projection, stage0_target,
)
from bootstrap.stage0_v14_artifacts import REVISIONS, elf_receipt
from bootstrap.stage0_v14_launcher import pinned_file, receipt, save_receipt
from bootstrap.stage0_v17_launcher import link
from bootstrap_conformance import BootstrapError, Run, digest, executable, input_files, native_artifact, require

REVISION = "77c234a5bfedbaeb95de3520bf6735f345b2eb0a"
TREE = "fd1b6856537d3442d1c211d1d5a36b4c9d4e7838"
SNAPSHOT = "084ad95c711128a72a86eed0c5917af097be3723a266d5499237eb6bb1c6f3a0"
ENTRY = "9f0bd5a2124539f644f7a4c0d80376213e6f38a72f0e13bb45d50bae474e7ac8"
IMPLEMENTATION = "1172116a47dfce28ffbe2742293f97712ebe0690bc78180de8192386f1659d47"
FIELD_SHA256 = "3b7e5821fa6fd4a33a5b29f761d07eec8d137efd6796b4a5ede601c048d94319"
RUST_SHA256 = "798d57befc00e8376a8d7ce6da865e4eaad1b82a4167d8496a4511558d2b4c87"
ROW_BYTES = 75335
NATIVE_MAX = 98304
PORTABLE_MAX = 16384
LEVELS = ("O0", "O3")
TARGET_ARGS = (PROJECT, IMPLEMENTATION, CONTRACT, BODY_SIGNATURE, *DEPENDENCIES)
SOURCE_PIN = {"commit": REVISION, "tree": TREE, "snapshot": SNAPSHOT}
FIELD_PIN = {"snapshot": SNAPSHOT, "implementation": IMPLEMENTATION, "contract": CONTRACT,
             "signature": BODY_SIGNATURE, "fields_sha256": FIELD_SHA256, "bytes": ROW_BYTES}


def read_row(stream):
    # One additional byte distinguishes the exact maximum from a longer input.
    data = stream.read(ROW_BYTES + 1)
    require(len(data) <= ROW_BYTES, f"row exceeds the {ROW_BYTES}-byte carrier limit")
    require(len(data) == ROW_BYTES, "truncated v21 lowerer row")
    require(hashlib.sha256(data).hexdigest() == FIELD_SHA256, "v21 lowerer row digest differs")
    return data


def native_target(record, level):
    native = record["levels"][level]["native"]
    binary = Path(native["path"])
    require(native_artifact(binary) == {key: native[key] for key in ("path", "sha256")},
            f"{level}: native executable differs from its pin")
    invocation, = (item for item in record["commands"] if item["name"] == f"direct-{level}")
    require(invocation["argv"] == [str(binary), *TARGET_ARGS]
            and invocation["stdin"]["sha256"] == FIELD_SHA256 and invocation["exit"] == 0
            and invocation["stdout_sha256"] == record["rust_sha256"],
            f"{level}: missing the exact native target invocation")
    return binary


def carry(args):
    require(args.receipt.is_absolute(), "the target receipt path must be absolute")
    record = receipt(args.receipt, args.receipt_sha256, "adr016-v21-lowerer-native-target")
    require(record["source"] == SOURCE_PIN and record["row"] == FIELD_PIN, "v21 source or row pin differs")
    require(record["target"] == list(TARGET_ARGS), "v21 target or dependency pin differs")
    require(record["rust_sha256"] == RUST_SHA256, "v21 projected Rust pin differs")
    require(record["native_maximum_bytes"] == NATIVE_MAX >= ROW_BYTES, "native input bound differs")
    export, = (item for item in record["commands"] if item["name"] == "fields-lowerer")
    require(export["exit"] == 0 and export["stdout_sha256"] == FIELD_SHA256
            and export["argv"][1] == "bundle-fields"
            and export["argv"][3:] == [SNAPSHOT, KERNEL, IMPLEMENTATION, CONTRACT, BODY_SIGNATURE],
            "missing the exact authenticated reader export")
    data = read_row(sys.stdin.buffer)
    binary = native_target(record, args.level)
    result = subprocess.run([binary, *TARGET_ARGS], input=data, capture_output=True, timeout=30,
                            env={"PATH": "/usr/bin:/bin", "LC_ALL": "C"})
    require(result.returncode == 0 and not result.stderr
            and hashlib.sha256(result.stdout).hexdigest() == record["rust_sha256"],
            "native projection differs from its pinned result")
    native_target(record, args.level)
    pinned_file(args.receipt, args.receipt_sha256)
    sys.stdout.buffer.write(result.stdout)


def prepare(args, run, checkout):
    pinned = args.tool_receipt.absolute()
    upstream = receipt(pinned, args.tool_receipt_sha256, "adr016-v17-public-source-command-handoff")
    require(upstream["revisions"]["seed"]["revision"] == REVISIONS["seed"]
            and upstream["revisions"]["reader"]["revision"] == REVISIONS["reader"], "unexpected tool source pins")
    seed = pinned_file(pinned.with_name("llmlang-stage0"), upstream["stage0"]["sha256"])
    reader = pinned_file(pinned.with_name("reader"), upstream["reader"]["sha256"])
    rustc, linker, z3 = map(executable, (args.rustc, args.linker, args.z3))
    for tool in (rustc, linker, z3):
        pinned_file(tool, upstream["tools"]["sha256"][str(tool)])
    run.environment["Z3"] = str(z3)
    git, readelf = (executable(Path(path)) for path in ("/usr/bin/git", "/usr/bin/readelf"))
    require(not run.command("checkout-status", git, "-C", checkout, "status", "--porcelain").stdout,
            "expected a clean checkout")
    require(run.command("v21-tree", git, "-C", checkout, "rev-parse",
                        f"{REVISION}^{{tree}}").stdout.decode().strip() == TREE, "unexpected v21 source tree")
    source = run.root / "source-v21"
    source.mkdir()
    archive(run, git, checkout, "v21", REVISION, source, (*SYSTEM, seed_suite.PACKAGES / KERNEL))
    bundle = run.root / "v21-bundle"
    seed_suite.write_bundle(bundle, source, KERNEL, seed_suite.HOSTED, snapshots=SNAPSHOTS | {KERNEL: SNAPSHOT})
    source_files, bundle_files = input_files(source), input_files(bundle)
    row, field = export_fields(run, reader, "lowerer", bundle, SNAPSHOT, IMPLEMENTATION, BODY_SIGNATURE, FIELD_SHA256)
    with row.open("rb") as stream:
        read_row(stream)
    wrong = run.command("reader-wrong-snapshot", reader, "bundle-fields", bundle, V19_SNAPSHOT,
                        KERNEL, IMPLEMENTATION, CONTRACT, BODY_SIGNATURE, exit_status=1)
    require(not (wrong.stdout or wrong.stderr), "reader exported fields for the wrong snapshot")
    native_rust, _ = stage0_target(run, seed, bundle, "v21-native", ENTRY)
    levels, outputs = {}, []
    for level in LEVELS:
        binary = link(run, rustc, linker, native_rust, f"v21-native-{level}", int(level[1:]))
        outputs.append(projection(run, f"direct-{level}", binary, row, field, 0))
        levels[level] = {"native": elf_receipt(run, readelf, f"v21-native-{level}", binary)}
    require(outputs[0] == outputs[1] and hashlib.sha256(outputs[0]).hexdigest() == RUST_SHA256,
            "native v21 lowerer output differs from the pinned Rust")
    require(input_files(source) == source_files and input_files(bundle) == bundle_files, "archived inputs changed")
    pinned_file(pinned, args.tool_receipt_sha256)
    pinned_file(seed, upstream["stage0"]["sha256"])
    pinned_file(reader, upstream["reader"]["sha256"])
    for tool in (rustc, linker, z3):
        pinned_file(tool, upstream["tools"]["sha256"][str(tool)])
    target = save_receipt(run, "v21-lowerer-target.json", {
        "scope": "adr016-v21-lowerer-native-target", "source": SOURCE_PIN, "row": FIELD_PIN,
        "source_archive_sha256": digest(run.root / "archive-v21.stdout"), "source_files": source_files,
        "tool_receipt_sha256": args.tool_receipt_sha256, "tools": upstream["tools"],
        "stage0_sha256": upstream["stage0"]["sha256"], "reader_sha256": upstream["reader"]["sha256"],
        "target": list(TARGET_ARGS), "native_maximum_bytes": NATIVE_MAX,
        "native_rust_sha256": digest(native_rust), "levels": levels,
        "rust_sha256": hashlib.sha256(outputs[0]).hexdigest(),
    })
    return row, target


def verify(args):
    output, checkout = args.output.resolve(), args.checkout.resolve(strict=True)
    require(output != checkout and checkout not in output.parents, "output must be outside checkout")
    run = Run(output, output)
    row, target = prepare(args, run, checkout)
    record = json.loads(target.read_bytes())
    target_sha = digest(target)
    exact = row.read_bytes()
    cases = {
        "truncated": (exact[:-1], b"truncated v21 lowerer row"),
        "malformed-length": (b"\xff\xff\xff\xff" + exact[4:], b"v21 lowerer row digest differs"),
        "over-bound": (exact + b"\x00", b"row exceeds the 75335-byte carrier limit"),
    }
    fixtures = {}
    for name, (data, message) in cases.items():
        path = output / f"{name}.fields"
        path.write_bytes(data)
        fixtures[name] = (path, message)
    cli = (sys.executable, "-B", Path(__file__).resolve(), "carry")
    levels = {}
    for level in LEVELS:
        command = (*cli, "--receipt", target, "--receipt-sha256", target_sha, "--level", level)
        accepted = run.command(f"canonical-{level}", *command, stdin_path=row)
        require(not accepted.stderr and hashlib.sha256(accepted.stdout).hexdigest() == record["rust_sha256"],
                f"{level}: carrier emitted different Rust")
        for name, (path, message) in fixtures.items():
            refused = run.command(f"{name}-{level}", *command, stdin_path=path, exit_status=1)
            require(not refused.stdout and refused.stderr == message + b"\n",
                    f"{level}: {name} escaped the carrier gate")
        levels[level] = {"native": record["levels"][level]["native"], "rust_sha256": record["rust_sha256"]}

    altered = {
        "wrong-carrier-snapshot": (record | {"source": SOURCE_PIN | {"snapshot": V19_SNAPSHOT}},
                                   b"v21 source or row pin differs"),
        "wrong-carrier-dependency": (record | {"target": [*TARGET_ARGS[:-2], *reversed(DEPENDENCIES)]},
                                     b"v21 target or dependency pin differs"),
    }
    for name, (data, message) in altered.items():
        path = output / f"{name}.json"
        path.write_text(json.dumps(data), encoding="utf-8")
        rejected = run.command(name, *cli, "--receipt", path, "--receipt-sha256", digest(path),
                               "--level", "O0", stdin_path=row, exit_status=1)
        require(not rejected.stdout and rejected.stderr == message + b"\n", "altered target receipt was accepted")
    return save_receipt(run, "v21-lowerer-carrier.json", {
        "scope": "adr016-v21-exact-lowerer-carrier", "native_target_receipt_sha256": target_sha,
        "input_sha256": FIELD_SHA256, "maximum_bytes": ROW_BYTES, "native_maximum_bytes": NATIVE_MAX,
        "published_portable_maximum_bytes": PORTABLE_MAX, "snapshot": SNAPSHOT,
        "target": list(TARGET_ARGS), "levels": levels, "rejected_cases": [*cases, *altered],
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    carrier = commands.add_parser("carry")
    proof = commands.add_parser("verify")
    carrier.add_argument("--receipt", type=Path, required=True)
    carrier.add_argument("--receipt-sha256", required=True)
    carrier.add_argument("--level", choices=LEVELS, required=True)
    carrier.set_defaults(action=carry)
    for name in ("checkout", "output", "tool-receipt", "rustc", "linker", "z3"):
        proof.add_argument(f"--{name}", type=Path, required=True)
    proof.add_argument("--tool-receipt-sha256", required=True)
    proof.set_defaults(action=verify)
    args = parser.parse_args()
    try:
        result = args.action(args)
        if result is not None:
            print(result)
    except (BootstrapError, KeyError, OSError, ValueError, subprocess.TimeoutExpired) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
