"""Produce the v14 host stdio archive and link freshly projected launcher Rust."""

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
    CONTRACT, FRAME, KERNEL, LAUNCH_FIELDS, LAUNCH_RUST, REVISIONS, SIGNATURE,
    SNAPSHOTS, STDIO, elf_receipt,
)
from bootstrap_conformance import (
    BootstrapError, RUST_COMMIT, RUST_VERSION, TARGET, Z3_VERSION, Run, digest,
    executable, input_files, native_artifact, require,
)

STDIO_PACKAGE = "bootstrap_scalar_stdio"
ARCHIVE = "libllmlang_native.rlib"
EXPORTS = {
    f"{STDIO_PACKAGE}.{name}": f"llmlang_source_{implementation}"
    for name, implementation in {
        "stdin": "952aa0e3e7cd2d164265604fbc3c0bc423139a6b6c58670ab02021cd186dc6d4",
        "read": "9f93e948a0a9092f4da954014ba1f279ad62f75cd3d7986e62d44a347b1a4781",
        "stdout": "dcb2aba0c52cf2cd4fae0f83e1f056e20952d0ea26afa2ed25508897cff58ccb",
        "write_all": "b0f456692d30a2ed462096d23ec9088581f13741e661eb65270bc12e2dda3a5f",
    }.items()
}
# Each row pins the stored implementation, signature and canonical field bytes.
FIELDS = {
    "capacity": (
        "5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90",
        "06628e673b26c4b5b3cba64f573e18b11606b7cf83a4cf640fd44a1536118557",
        "48d470d573332cdcfc2fffc242c892022f6d35b57d72505d6201f24d0a2d0ef4",
    ),
    "offset": (
        "40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139",
        "0a087b295b63a1c0d03b097c9430bd1dd7a7661a4215035fc01f583fd255f898",
        "995641483077649583c6addfecb8d40dcd10a2de14741960929d4fb81be67c5a",
    ),
    "read": (
        "c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c",
        "28506ea30e1314d283abf03e44647c5cc51b54e178633c9c1c6a2e2c72dcdecb",
        "8f6f5bf687c296d119a6e9b93097b24aef6e3dc484a18c2723f038bc33bde1df",
    ),
    "span": (
        "5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274",
        "898739562069dd379a4e74879a1760568ebee3757c9ac7d49760e24b8bf91fb6",
        "31515b1f0549b9f9b39de5f35a0cfd64251cb0df2459b54e6e1cd996eb5b8b2d",
    ),
    "validate": (
        "8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4",
        "83299827cf2d043bcf0045720fa34cdd81dbfaa4b1f35ef87e39619e6762e939",
        "a95b861d5a8a44e69ae460c9c32c5b7c0d0a63e21e70d6873f6a0d561f91d383",
    ),
    "emit": (
        "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3",
        "92cc8408632a0ca1e8854bdc7a9a0fc230e49f614542ad8cd54c40e4dab9bef8",
        "758002c3588815081d3fd1039978b1b734d4a26ad9d24020dc2e96017bcf0b2b",
    ),
    "launch": (FRAME, SIGNATURE, LAUNCH_FIELDS),
}


def pinned_file(path, expected):
    require(path.is_file() and not path.is_symlink() and digest(path) == expected,
            f"{path.name}: SHA-256 differs from pin")
    return path


def receipt(path, checksum, scope):
    data = json.loads(pinned_file(path, checksum).read_bytes())
    require(data["scope"] == scope, f"{path.name}: unexpected producer scope")
    return data


def save_receipt(run, name, data):
    path = run.root / name
    path.write_text(json.dumps(data | {"commands": run.commands}, indent=2, sort_keys=True) + "\n",
                    encoding="utf-8")
    return path


def setup(args):
    checkout, output = args.checkout.resolve(strict=True), args.output.resolve()
    require(checkout != output and checkout not in output.parents, "output must be outside the checkout")
    run = Run(output, output)
    git = executable(Path("/usr/bin/git"))
    rustc = executable(args.rustc)
    pinned_file(rustc, args.rustc_sha256)
    version = run.command("rustc-version", rustc, "-vV").stdout.decode().splitlines()
    require({f"release: {RUST_VERSION}", f"commit-hash: {RUST_COMMIT}", f"host: {TARGET}"} <= set(version),
            f"expected rustc {RUST_VERSION} for {TARGET}")
    source = output / "source"
    source.mkdir()
    return run, git, checkout, rustc, version, source


def produce_stdio(args):
    host = pinned_file(executable(args.server), args.server_sha256)
    z3 = pinned_file(executable(args.z3), args.z3_sha256)
    run, git, checkout, rustc, version, source = setup(args)
    paths = {name: seed_suite.PACKAGES / name for name in (*seed_suite.DEPENDENCIES, STDIO_PACKAGE)}
    snapshots = {name: SNAPSHOTS[name] for name in seed_suite.DEPENDENCIES} | {STDIO_PACKAGE: STDIO}
    archive(run, git, checkout, "stdio-sources", REVISIONS["kernel"], source,
            (seed_suite.SEED_MANIFEST.parent, *paths.values()))
    fingerprints = {name: input_files(source / path) for name, path in paths.items()}
    require(run.command("z3-version", z3, "--version").stdout.decode().strip() == Z3_VERSION,
            f"expected {Z3_VERSION}")
    sys.path.insert(0, str(source / seed_suite.SEED_MANIFEST.parent / "tests"))
    from mcp_e2e import server, shutdown_suite_daemons

    request = {"snapshot_id": STDIO, "target": "linux-x86_64", "optimize": True}
    output = run.root / ARCHIVE
    run.environment.update(RUSTC=str(rustc), Z3=str(z3))
    with patch.dict(os.environ, run.environment, clear=True):
        try:
            with server(host, run.root / "host-state") as client:
                for name, relative in paths.items():
                    imported = client.call("import_package", {"path": str(source / relative)})
                    require(imported["snapshot_id"] == snapshots[name], f"{name}: wrong imported snapshot")
                build = client.call("build_package", request)
                require(build["exports"] == EXPORTS, "host stdio archive exports differ from exact v14 bindings")
                artifact = Path(build["artifact"])
                require(artifact.suffix == ".rlib", "expected host stdio Rust archive")
                checksum = digest(artifact)
                shutil.copyfile(artifact, output)
                pinned_file(output, checksum)
        finally:
            shutdown_suite_daemons()
    require(fingerprints == {name: input_files(source / path) for name, path in paths.items()},
            "host package sources changed during build")
    tools = {"server": (host, args.server_sha256), "rustc": (rustc, args.rustc_sha256),
             "z3": (z3, args.z3_sha256)}
    for path, checksum in tools.values():
        pinned_file(path, checksum)
    return save_receipt(run, "stdio-archive.json", {
        "scope": "adr016-v14-host-stdio-archive", "producer": "host-mcp-build-package",
        "revision": REVISIONS["kernel"], "source_archive_sha256": digest(run.root / "archive-stdio-sources.stdout"),
        "source_files": fingerprints, "package_snapshots": snapshots, "request": request, "exports": EXPORTS,
        "archive": {"name": ARCHIVE, "sha256": digest(output)},
        "rustc_version": version,
        "tools": {name: {"path": str(path), "sha256": checksum} for name, (path, checksum) in tools.items()},
    })


def stage0_inputs(path, checksum, rustc_sha256):
    data = receipt(path, checksum, "adr016-stage0-v14-projector-inputs")
    require({name: pin["revision"] for name, pin in data["revisions"].items()} == REVISIONS,
            "Stage 0 receipt identifies different sources")
    require(rustc_sha256 in {value for name, value in data["host_tools"]["sha256"].items()
                            if Path(name).name == "rustc"}, "Stage 0 receipt identifies a different rustc")
    bundle = path.parent / "kernel-bundle"
    original_bundle = Path(data["elf"]["kernel"]["path"]).parent / bundle.name
    require(input_files(bundle) == data["source_files"][str(original_bundle)],
            "Stage 0 bundle differs from receipt")
    for name in ("kernel", "reader"):
        require(data[name]["built_by"] == "stage0", f"{name}: wrong producer")
        pinned_file(path.parent / name, data["elf"][name]["sha256"])
        pinned_file(path.parent / f"{name}.rs", data[name]["rust_sha256"])
    return bundle, data


def stdio_input(path, checksum, rustc_sha256):
    data = receipt(path, checksum, "adr016-v14-host-stdio-archive")
    require(data["producer"] == "host-mcp-build-package" and data["revision"] == REVISIONS["kernel"]
            and data["request"] == {"snapshot_id": STDIO, "target": "linux-x86_64", "optimize": True}
            and data["exports"] == EXPORTS
            and data["package_snapshots"] == ({name: SNAPSHOTS[name] for name in seed_suite.DEPENDENCIES}
                                             | {STDIO_PACKAGE: STDIO}),
            "host archive pin or export set does not match v14")
    require(data["tools"]["rustc"]["sha256"] == rustc_sha256, "host archive used a different rustc")
    require(data["archive"]["name"] == ARCHIVE, "unexpected archive name")
    archive_path = pinned_file(path.parent / ARCHIVE, data["archive"]["sha256"])
    with archive_path.open("rb") as stream:
        require(stream.read(8) == b"!<arch>\n", "invalid Rust archive header")
    return archive_path, data


def project(run, root, bundle):
    modules = []
    pins = {name: (implementation, CONTRACT, signature)
            for name, (implementation, signature, _) in FIELDS.items()}
    pair = {name: value[:2] for name, value in pins.items()}
    modes = {
        "capacity": ("project-helper", ()),
        "offset": ("project-helper", ()),
        "read": ("project-helper", ()),
        "span": ("project-span-helper", pair["offset"] + pair["read"]),
        "validate": ("project-validator", pair["capacity"] + pair["span"] + pair["offset"] + pair["read"]),
        "emit": ("project-emitter", (SNAPSHOTS["builtin"], SNAPSHOTS["stdlib"])),
        "launch": ("project-launch", (STDIO,)),
    }
    records = {}
    for name, (mode, extra) in modes.items():
        fields = run.command(f"fields-{name}", root / "reader", "bundle-fields", bundle,
                             SNAPSHOTS[KERNEL], KERNEL, *pins[name])
        require(not fields.stderr and hashlib.sha256(fields.stdout).hexdigest() == FIELDS[name][2],
                f"{name}: authenticated fields differ from pinned bytes")
        fields_path = run.root / f"{name}.fields"
        fields_path.write_bytes(fields.stdout)
        result = run.command(f"project-{name}", root / "kernel", mode, *pins[name], *extra,
                             stdin_path=fields_path)
        require(result.stdout and not result.stderr, f"{name}: expected projected Rust")
        rust_path = run.root / f"{name}.rs"
        rust_path.write_bytes(result.stdout)
        modules.append(result.stdout)
        records[name] = {"producer": "stage0-built-v14-kernel", "fields_sha256": digest(fields_path),
                         "rust_sha256": digest(rust_path)}
    require(records["launch"]["rust_sha256"] == LAUNCH_RUST, "launcher Rust differs from v14")
    source = run.root / "projected-launcher.rs"
    source.write_bytes(b"".join(modules))
    return source, records


def link_launcher(args):
    stage0 = args.stage0_receipt.absolute()
    stdio = args.stdio_receipt.absolute()
    archive_path, stdio_data = stdio_input(stdio, args.stdio_receipt_sha256, args.rustc_sha256)
    bundle, stage0_data = stage0_inputs(stage0, args.stage0_receipt_sha256, args.rustc_sha256)
    linker = pinned_file(executable(args.linker), args.linker_sha256)
    run, git, checkout, rustc, version, source = setup(args)
    archive(run, git, checkout, "parity-fixture", REVISIONS["kernel"], source,
            (seed_suite.SEED_MANIFEST.parent,))
    projected, components = project(run, stage0.parent, bundle)
    target = run.root / "projected-launcher"
    local_archive = run.root / ARCHIVE
    shutil.copyfile(archive_path, local_archive)
    pinned_file(local_archive, stdio_data["archive"]["sha256"])
    run.command("link-launcher", rustc, "--edition=2021", "--target", TARGET, "--crate-name",
                "bootstrap_v14_launcher", "-C", "overflow-checks=yes", "-C", "opt-level=3", "-C",
                f"linker={linker}", "--extern", f"llmlang_native={local_archive}", projected, "-o", target)
    sys.path.insert(0, str(source / seed_suite.SEED_MANIFEST.parent / "tests"))
    from bootstrap_scalar_own_launch_e2e import compare_processes, compiler_inputs

    run.environment["RUSTC"] = str(rustc)
    with patch.dict(os.environ, run.environment, clear=True):
        compare_processes(run.root, stage0.parent / "kernel", target)
    stage0_inputs(stage0, args.stage0_receipt_sha256, args.rustc_sha256)
    stdio_input(stdio, args.stdio_receipt_sha256, args.rustc_sha256)
    pinned_file(rustc, args.rustc_sha256)
    pinned_file(linker, args.linker_sha256)
    return save_receipt(run, "launcher-handoff.json", {
        "scope": "adr016-v14-public-input-launcher-handoff",
        "stage0_receipt_sha256": args.stage0_receipt_sha256, "seed_build": stage0_data["seed_build"],
        "stdio_receipt_sha256": args.stdio_receipt_sha256, "stdio": stdio_data["archive"],
        "projection_kernel": stage0_data["elf"]["kernel"], "reader": stage0_data["elf"]["reader"],
        "compiler_components": components, "projected_rust_sha256": digest(projected),
        "artifact": elf_receipt(run, executable(Path("/usr/bin/readelf")), "launcher", target),
        "tools": {"rustc": args.rustc_sha256, "rustc_version": version, "linker": args.linker_sha256},
        "parity_fixture_archive_sha256": digest(run.root / "archive-parity-fixture.stdout"),
        "parity": {"frames": len(compiler_inputs()), "process_failures": 6},
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    host = commands.add_parser("produce-stdio")
    link = commands.add_parser("link-launcher")
    for command in (host, link):
        for name in ("checkout", "output", "rustc"):
            command.add_argument(f"--{name}", required=True, type=Path)
        command.add_argument("--rustc-sha256", required=True)
    for command, names in ((host, ("server", "z3")), (link, ("linker", "stage0-receipt", "stdio-receipt"))):
        for name in names:
            command.add_argument(f"--{name}", required=True, type=Path)
            command.add_argument(f"--{name}-sha256", required=True)
    host.set_defaults(action=produce_stdio)
    link.set_defaults(action=link_launcher)
    args = parser.parse_args()
    try:
        print(args.action(args))
    except (AssertionError, BootstrapError, KeyError, OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
