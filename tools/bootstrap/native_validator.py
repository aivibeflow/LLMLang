"""Emit the bounded frame validator and its pinned helper closure."""

import argparse
import json
from pathlib import Path
import sys

from bootstrap.native_package_to_rust import MAX_PROJECTION_INPUT, PIN, Transport, select_fields, sha256
from bootstrap.seed_suite import SNAPSHOTS
from bootstrap_conformance import BootstrapError, native_artifact, require


FIXTURE = Path(__file__).with_name("provider-validator")
PROJECTIONS = {
    "capacity": ("project-helper", ()),
    "offset": ("project-helper", ()),
    "read": ("project-helper", ()),
    "span": ("project-span-helper", ("offset", "read")),
    "validate": ("project-validator", ("capacity", "span", "offset", "read")),
    "emit": ("project-emitter", ()),
}
ROLES = ("capacity", "offset", "read", "span", "validate")
EMITTER_KERNEL = "9ed4d858bf74e52cab098e62cbf1a4be235106d4"
EMITTER_KERNEL_SNAPSHOT = "5dca2d8e067c3ece8c0532153a8967d8d7c704ee8dc94e02890c16c3b8360d7e"
EMITTER_DEPENDENCIES = ("builtin", "stdlib")
PIN_NAMES = ("implementation_pin", "contract_pin", "signature_pin")


def selected_roles(with_emitter):
    return (*ROLES, "emit") if with_emitter else ROLES


def interface_name(role):
    return f"scalar_validator_{role}.{role}"


def projection_args(kernel, role, selections):
    mode, dependencies = PROJECTIONS[role]
    pins = [selections[role][key] for key in PIN_NAMES]
    links = [selections[dep][key] for dep in dependencies for key in PIN_NAMES[:2]]
    if role == "emit":
        links.extend(SNAPSHOTS[dep] for dep in EMITTER_DEPENDENCIES)
    return [str(kernel), mode, *pins, *links]


def fixture_pins(emitter_snapshot=None):
    pins = json.loads((FIXTURE / "pins.json").read_bytes())
    if emitter_snapshot is not None:
        require(PIN.fullmatch(emitter_snapshot), "expected a lowercase emitter snapshot pin")
        pins["roles"]["emit"]["snapshot_id"] = emitter_snapshot
    return pins


def compile_validator(packages, reader, kernel, emitter_snapshot=None):
    pins = fixture_pins(emitter_snapshot)
    with_emitter = emitter_snapshot is not None
    artifacts = {"reader": native_artifact(reader), "kernel": native_artifact(kernel)}
    transport = Transport()
    fields = {}
    selections = {}
    for role in selected_roles(with_emitter):
        expected = pins["roles"][role]
        require(expected["interface"] == interface_name(role), f"{role}: invalid fixture interface")
        limit = {"validate": 8192, "emit": 12288}.get(role, MAX_PROJECTION_INPUT)
        fields[role], selections[role] = select_fields(
            transport, reader, packages / role, expected["interface"], expected["snapshot_id"],
            expected["signature_pin"], expected["fields_sha256"], limit,
        )
        require(all(selections[role][name] == expected[name] for name in PIN_NAMES),
                f"{role}: provider resolved different pins")

    modules = []
    for role in selected_roles(with_emitter):
        args = projection_args(kernel, role, selections)
        module = transport.call(f"{args[1]}:{role}", *args, stdin=fields[role])
        require(sha256(module) == pins["roles"][role]["rust_sha256"],
                f"{role}: emitted Rust differs from fixture")
        modules.append(module)
    rust = b"".join(modules)
    output_pin = "combined_rust_sha256" if with_emitter else "rust_sha256"
    require(sha256(rust) == pins[output_pin], "combined Rust differs from fixture")
    require(artifacts == {"reader": native_artifact(reader), "kernel": native_artifact(kernel)},
            "native executable changed during the run")
    return rust, {
        "scope": ("native-validator-emitter-package-to-rust" if with_emitter
                  else "native-validator-package-to-rust"),
        "artifacts": artifacts,
        "selections": selections,
        "rust_sha256": sha256(rust),
        "commands": transport.commands,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reader", type=Path, required=True)
    parser.add_argument("--kernel", type=Path, required=True)
    parser.add_argument("--evidence", type=Path)
    parser.add_argument("--emitter-snapshot", help="also project the emitter from this published snapshot")
    parser.add_argument("packages", type=Path)
    args = parser.parse_args()
    try:
        require(args.evidence is None or not args.evidence.exists(), "evidence path already exists")
        rust, receipt = compile_validator(args.packages.resolve(strict=True), args.reader.resolve(strict=True),
                                          args.kernel.resolve(strict=True), args.emitter_snapshot)
        if args.evidence is not None:
            with args.evidence.open("x", encoding="utf-8") as stream:
                stream.write(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    except (BootstrapError, OSError, ValueError, KeyError) as exc:
        print(exc, file=sys.stderr)
        return 1
    sys.stdout.buffer.write(rust)
    return 0


if __name__ == "__main__":
    sys.exit(main())
